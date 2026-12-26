// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/analyzer.pas (with ANALYZER_REPORT), step 2b-2: the
//! definitional blocks (Definition, Registration, Notation) and what only
//! they reach: the patterns and redefinitions of predicates, functors,
//! modes, attributes and structures, the correctness conditions, the
//! properties, the definientia and the definitional theorems, the
//! clusters, identifications, reductions and property registrations,
//! and the notation patterns.
//!
//! The globals of this part of the unit are the fields of `DefState`
//! (`Analyzer::d`). Quirks are reproduced and documented in
//! PORTING_NOTES.md ("Definitional blocks").

use super::{new_univ_list, Analyzer};
use crate::builtin::{RQ_BELONGS_TO, RQ_SET_MODE};
use crate::correl::*;
use crate::enums::{constructor_kind, notat_kind, prop_bit};
use crate::enums::{
    ConstructorsKind, NotationKind, PropertyKind, ALL_NOTATION_KINDS, ALL_PROPERTY_KINDS,
};
use crate::generato::{AttrNode, Exp, RsnBody, RsnRec};
use crate::identify::{
    rel_assign, Def, DefPart, Definiens, IdPattern, Identify, PartDef, PropertyReg, Reduction,
};
use crate::lexicon::*;
use crate::limits::MAX_ARG_NBR;
use crate::xmldict::*;
use mizar_parser::Position;

/// CorrCondNbr
const CORR_COND_NBR: usize = 6;
/// The CorrectnessKind numbers (ord(sy...))
const SY_COHERENCE: usize = 1;
const SY_COMPATIBILITY: usize = 2;
const SY_CONSISTENCY: usize = 3;
const SY_EXISTENCE: usize = 4;
const SY_UNIQUENESS: usize = 5;
const SY_REDUCIBILITY: usize = 6;

/// Nr2CorrEl (xmldict)
const NR_2_CORR_EL: [&[u8]; 7] = [
    EL_UNKNOWN_CORR_COND,
    EL_COHERENCE,
    EL_COMPATIBILITY,
    EL_CONSISTENCY,
    EL_EXISTENCE,
    EL_UNIQUENESS,
    EL_REDUCIBILITY,
];

const ERR_FIELD_HOMONIMY: i32 = 91;
const ERR_FIELD_TYPE_INCONSISTENT: i32 = 92;
const ERR_INCOMPLETE_PREFIX: i32 = 93;
const ERR_NON_STRUCT_PREFIX: i32 = 94;

/// The array size of ConstNr, LocusAsConst, gPrimaries, LociOcc
/// ([1..2*MaxArgNbr]; Pascal has no range check)
const ARR: usize = 2 * MAX_ARG_NBR + 1;

/// gDefNode
#[derive(Default)]
pub(super) struct DefNodeRec {
    means_occurs: u8,
    specified: bool,
    pos2: Position,
    kind: u8,
    lab_nr: i32,
    lab_id: i32,
    length: i32,
    primaries: Vec<Typ>,
}

/// DefNode. nPrefix (the RSN entry g.LastEntry when the node was made)
/// is kept as the length of the chain then: the chain of the block only
/// grows, so the entry is found by skipping the newer ones.
struct DefNode {
    means_occurs: u8,
    constr_kind: u8,
    constr_nr: i32,
    sk_it: i32,
    sk_id: i32,
    sk_lab_id: i32,
    sk_var_nbr: i32,
    ddef: Option<Def>,
    prefix_len: usize,
    essentials: Vec<i32>,
    primary_list: Vec<Typ>,
}

/// _IdentifyData
struct IdentifyData {
    err: bool,
    pattern: IdPattern,
    args_set: Vec<i32>,
}

/// The globals of analyzer.pas used by the definitional blocks
pub(crate) struct DefState {
    /// ArticleID
    pub(super) article_id: Vec<u8>,
    redef_antonym: bool,
    redef: bool,
    specified: bool,
    properties_occ: bool,
    properties: PropertiesRec,
    status_of_properties: i32,
    /// gDefiniens (kept between the items, as in Pascal)
    definiens: Option<Def>,
    superfluous: i32,
    d_prim_length: i32,
    which_one: i32,
    const_nr: Vec<i32>,
    locus_as_const: Vec<i32>,
    /// gPrimaries[1..]: the entries beyond gPrimNbr are left as they were
    /// (disposed in Pascal)
    primaries: Vec<Option<Typ>>,
    loci_occ: Vec<bool>,
    non_permissive: bool,
    prim_nbr: i32,
    bound_inc: i32,
    bound_for_first: i32,
    bound_for_second: i32,
    bound_for_it: i32,
    /// gCorrCond[0..CorrCondNbr]
    corr_cond: Vec<Option<Frm>>,
    definiendum_args: TrmList,
    def_args_error: bool,
    def_node: DefNodeRec,
    definition_list: Vec<DefNode>,
    essentials: Vec<i32>,
    property_cond: Option<Frm>,
    select_representation: Vec<Option<Trm>>,
    selector_nr: Vec<i32>,
    prim_length: i32,
    visible1: i32,
    visible2: i32,
    first_arg: i32,
    second_arg: i32,
    prop_pos: Position,
    def_th_nr: i32,
    /// ConstrBase
    pub(crate) constr_base: [i32; 7],
    pub(crate) reg_cluster_base: i32,
    pub(crate) func_cluster_base: i32,
    pub(crate) cond_cluster_base: i32,
    pub(crate) reg_properties_base: i32,
    /// gIdentifications
    pub(crate) identifications: Vec<Identify>,
    /// gReductions
    pub(crate) reductions: Vec<Reduction>,
}

impl Default for DefState {
    fn default() -> Self {
        DefState {
            article_id: Vec::new(),
            redef_antonym: false,
            redef: false,
            specified: false,
            properties_occ: false,
            properties: PropertiesRec::default(),
            status_of_properties: 0,
            definiens: None,
            superfluous: 0,
            d_prim_length: 0,
            which_one: 0,
            const_nr: vec![0; ARR + 1],
            locus_as_const: vec![0; ARR + 1],
            primaries: vec![None; ARR + 1],
            loci_occ: vec![false; ARR + 1],
            non_permissive: false,
            prim_nbr: 0,
            bound_inc: 0,
            bound_for_first: 0,
            bound_for_second: 0,
            bound_for_it: 0,
            corr_cond: vec![None; CORR_COND_NBR + 1],
            definiendum_args: Vec::new(),
            def_args_error: false,
            def_node: DefNodeRec::default(),
            definition_list: Vec::new(),
            essentials: Vec::new(),
            property_cond: None,
            select_representation: vec![None; MAX_ARG_NBR + 1],
            selector_nr: vec![0; MAX_ARG_NBR + 1],
            prim_length: 0,
            visible1: 0,
            visible2: 0,
            first_arg: 0,
            second_arg: 0,
            prop_pos: Position::default(),
            def_th_nr: 0,
            constr_base: [0; 7],
            reg_cluster_base: 0,
            func_cluster_base: 0,
            cond_cluster_base: 0,
            reg_properties_base: 0,
            identifications: Vec::new(),
            reductions: Vec::new(),
        }
    }
}

/// NatSet.InsertElem
fn set_insert(s: &mut Vec<i32>, x: i32) {
    if let Err(i) = s.binary_search(&x) {
        s.insert(i, x);
    }
}

/// NatSet.ElemNr >= 0
fn set_has(s: &[i32], x: i32) -> bool {
    s.binary_search(&x).is_ok()
}

/// NatSet.DeleteElem
fn set_delete(s: &mut Vec<i32>, x: i32) {
    if let Ok(i) = s.binary_search(&x) {
        s.remove(i);
    }
}

/// SetLociOcc over a type (the type is not changed)
fn mark_loci_typ(occ: &mut [bool], t: &Typ) {
    let mut t = t.clone();
    within_typ(&mut t, &mut |x| {
        if x.sort == IK_TRM_LOCUS {
            occ[x.var_nr() as usize] = true;
        }
    });
}

/// ChangeBoundAndIt: it becomes the bound variable 1, the bound
/// variables are shifted by 1
fn change_bound_and_it(t: &mut Trm) {
    match t.sort {
        IK_TRM_IT => *t = new_var_trm(IK_TRM_BOUND, 1),
        IK_TRM_BOUND => *t.var_nr_mut() += 1,
        _ => {}
    }
}

/// ChangeBoundAndIt1 (it_nr 1) and ChangeBoundAndIt2 (it_nr 2): the
/// bound variables are shifted by 2
fn change_bound_and_it12(t: &mut Trm, it_nr: i32) {
    match t.sort {
        IK_TRM_IT => *t = new_var_trm(IK_TRM_BOUND, it_nr),
        IK_TRM_BOUND => *t.var_nr_mut() += 2,
        _ => {}
    }
}

/// NewGuard
fn new_guard(f: &Frm) -> Frm {
    if f.sort != IK_ERROR {
        let mut f = cp_frm(f);
        within_frm(&mut f, &mut |t| change_bound_and_it12(t, 1));
        f
    } else {
        f.clone()
    }
}

/// PartUniCond
fn part_uni_cond(tabs: &Tables, f: &Frm) -> Frm {
    if f.sort != IK_ERROR {
        let mut c1 = cp_frm(f);
        let mut c2 = cp_frm(f);
        within_frm(&mut c1, &mut |t| change_bound_and_it12(t, 1));
        within_frm(&mut c2, &mut |t| change_bound_and_it12(t, 2));
        new_impl(
            new_conj(c1, c2),
            new_eq_frm(
                tabs,
                new_var_trm(IK_TRM_BOUND, 1),
                new_var_trm(IK_TRM_BOUND, 2),
            ),
        )
    } else {
        f.clone()
    }
}

/// FormalArgs
fn formal_args(n: i32) -> TrmList {
    (1..=n).map(|i| new_var_trm(IK_TRM_LOCUS, i)).collect()
}

/// ReNewArgs: the first NbrOfElem-aNbr terms are dropped
fn renew_args(n: usize, mut args: TrmList) -> TrmList {
    let d = args.len().saturating_sub(n);
    args.drain(..d);
    args
}

fn part_frm(p: &DefPart) -> &Frm {
    match p {
        DefPart::Frm(f) => f,
        DefPart::Trm(_) => panic!("a term definiens used as a formula"),
    }
}

fn part_trm(p: &DefPart) -> &Trm {
    match p {
        DefPart::Trm(t) => t,
        DefPart::Frm(_) => panic!("a formula definiens used as a term"),
    }
}

/// NewInCorDef
fn new_incor_def() -> Def {
    Def {
        def_sort: IK_ERROR,
        partial_definientia: Vec::new(),
        otherwise: Some(DefPart::Frm(new_incor_frm())),
    }
}

impl Analyzer {
    // -----------------------------------------------------------------
    // State of the block

    fn it_typ(&self) -> &Typ {
        self.k.it_typ.as_ref().expect("ItTyp is nil")
    }

    fn fixed_typ(&self, i: i32) -> &Typ {
        self.k.fixed_var[i as usize]
            .typ
            .as_ref()
            .expect("FixedVar.nTyp is nil")
    }

    fn prim(&self, k: i32) -> &Typ {
        self.d.primaries[k as usize]
            .as_ref()
            .expect("gPrimaries entry is nil")
    }

    /// The last extension pattern of Notat[nk] (Items^[Count+fExtCount-1])
    fn last_ext(&mut self, nk: NotationKind) -> &mut Pattern {
        self.k.notat_ext[nk.index()]
            .last_mut()
            .expect("no extension pattern")
    }

    /// RenewPrimaries
    fn renew_primaries(&mut self, prev: i32) {
        self.d.prim_nbr = prev;
        self.d.d_prim_length = prev;
    }

    /// OpenDef
    fn open_def(&mut self) {
        self.k.in_word();
        self.d.non_permissive = true;
        self.d.prim_nbr = 0;
        self.d.d_prim_length = 0;
        self.k.def_base = self.k.g.var_nbr;
    }

    /// CloseDef
    fn close_def(&mut self) {
        for nk in ALL_NOTATION_KINDS {
            let ext = std::mem::take(&mut self.k.notat_ext[nk.index()]);
            for mut p in ext {
                if nk == NotationKind::Mode {
                    if let Some(e) = p.expansion.as_mut() {
                        clear_pids(&mut e.lower);
                        clear_pids(&mut e.upper);
                    }
                }
                self.k.notat[nk.index()].push(p);
            }
        }
        self.d.prim_nbr = 0;
        self.d.d_prim_length = 0;
        let r = std::mem::take(&mut self.k.registered_cluster_ext);
        self.k.registered_cluster.extend(r);
        for c in std::mem::take(&mut self.k.conditional_cluster_ext) {
            self.k.conditional_cluster.insert(&self.k.tabs, c);
        }
        for c in std::mem::take(&mut self.k.functor_cluster_ext) {
            let c = std::rc::Rc::try_unwrap(c)
                .unwrap_or_else(|_| panic!("a functor cluster still shared"));
            self.k.functor_cluster.insert(&self.k.tabs, c);
        }
    }

    /// The Rust part of Analyze for the definitional blocks: ConstrBase,
    /// the cluster bases (after Load_EnvConstructors), gCorrCond[0]
    pub(super) fn init_defs(&mut self, article_id: &[u8]) {
        self.d.article_id = article_id.to_vec();
        for (i, c) in self.k.tabs.constr.iter().enumerate() {
            self.d.constr_base[i] = c.len() as i32;
        }
        self.d.reg_cluster_base = self.k.registered_cluster.len() as i32;
        self.d.func_cluster_base = self.k.functor_cluster.items.len() as i32;
        self.d.cond_cluster_base = self.k.conditional_cluster.items.len() as i32;
        self.d.corr_cond[0] = Some(new_incor_frm());
    }

    /// RegPropertiesBase (after LoadPropertiesReg)
    pub(super) fn init_properties_base(&mut self) {
        self.d.reg_properties_base = self.k.properties_list.len() as i32;
    }

    /// ChangeToConst
    fn to_const_typ(&self, t: &mut Typ) {
        let (sup, cn) = (self.d.superfluous, &self.d.const_nr);
        within_typ(t, &mut |x| {
            if x.sort == IK_TRM_LOCUS {
                let nr = x.var_nr();
                x.sort = IK_TRM_CONSTANT;
                *x.var_nr_mut() = sup + cn[nr as usize];
            }
        });
    }

    /// AppendLocus
    fn append_locus(&mut self, t: Typ) {
        self.k.g.var_nbr += 1;
        let v = self.k.g.var_nbr as usize;
        self.rep.fixed_var_ident[v] = 0;
        self.k.fixed_var[v].typ = Some(t.clone());
        self.k.fixed_var[v].exp = false;
        if self.d.d_prim_length >= self.max_arg_nbr as i32 {
            panic!("OverflowError 937");
        }
        self.d.d_prim_length += 1;
        if self.d.prim_nbr >= self.max_arg_nbr as i32 {
            panic!("OverflowError 937");
        }
        self.d.prim_nbr += 1;
        self.k.g.gen_count += 1;
        let gc = self.k.g.gen_count;
        self.k.fixed_var[v].skel_const_nr = gc;
        self.d.locus_as_const[gc as usize] = v as i32;
        self.d.const_nr[self.d.prim_nbr as usize] = v as i32;
        let mut p = self.k.tabs.adjusted_type(&t);
        self.k.typ_to_loci(&mut p);
        self.d.primaries[self.d.prim_nbr as usize] = Some(p);
    }

    /// ParamDecl
    fn param_decl(&mut self, var_base: i32) {
        self.d.d_prim_length = self.k.g.gen_count + self.k.g.var_nbr - var_base;
        if self.d.d_prim_length > self.max_arg_nbr as i32 {
            panic!("OverflowError 479");
        }
        for i in var_base + 1..=self.k.g.var_nbr {
            if self.d.prim_nbr >= self.max_arg_nbr as i32 {
                panic!("OverflowError 937");
            }
            self.d.prim_nbr += 1;
            self.k.g.gen_count += 1;
            let gc = self.k.g.gen_count;
            self.k.fixed_var[i as usize].skel_const_nr = gc;
            self.d.locus_as_const[gc as usize] = i;
            self.d.const_nr[self.d.prim_nbr as usize] = i;
            let mut p = self.k.tabs.adjusted_type(self.fixed_typ(i));
            self.k.typ_to_loci(&mut p);
            self.d.primaries[self.d.prim_nbr as usize] = Some(p);
        }
    }

    /// LociList
    fn loci_list(&self, len: i32) -> TrmList {
        (self.d.superfluous + 1..=len)
            .map(|k| new_var_trm(IK_TRM_CONSTANT, self.d.locus_as_const[k as usize]))
            .collect()
    }

    /// CompatibleArgs (also sets gDefiniendumArgs)
    fn compatible_args(&mut self, l: i32) -> bool {
        let s = self.d.d_prim_length - l;
        self.d.def_args_error = false;
        let comp_error = |a: &mut Analyzer, nr: i32| {
            a.k.err_imm(nr);
            a.d.def_args_error = true;
            false
        };
        if s < 0 {
            return comp_error(self, 107);
        }
        for i in 1..=l {
            let t = self.k.subst[i as usize]
                .clone()
                .expect("CompatibleArgs: gSubstTrm entry is nil");
            if t.sort == IK_TRM_CONSTANT && self.k.fixed_var[t.var_nr() as usize].skel_const_nr != 0
            {
                if self.k.fixed_var[t.var_nr() as usize].skel_const_nr != s + i {
                    return comp_error(self, 109);
                }
            } else {
                return comp_error(self, 108);
            }
        }
        // PASCAL-ERROR 16: Pascal kept the arguments of an earlier redefinition
        // without a definiens of the same block after the new ones
        self.d.definiendum_args = (1..=l as usize)
            .map(|i| (**self.k.subst[i].as_ref().unwrap()).clone())
            .collect();
        true
    }

    /// WriteDefiniensLabel
    fn write_definiens_label(&mut self) {
        if self.d.def_node.means_occurs != b' ' {
            self.rep.o.int_attr(AT_NR, self.d.def_node.lab_nr);
            self.rep.o.int_attr(AT_VID, self.d.def_node.lab_id);
            self.rep.out_pos_as_attrs(self.d.def_node.pos2);
        }
    }

    // -----------------------------------------------------------------
    // Correctness conditions

    /// Coherence
    fn coherence(&mut self, ff: u8) -> Frm {
        let bvn = self.k.bound_var_nbr;
        match ff {
            b'M' => {
                let n = self.last_ext(NotationKind::Mode).prim_types.len() as i32;
                let args = self.loci_list(n);
                let w = self.d.which_one;
                let up = self
                    .k
                    .tabs
                    .at(ConstructorsKind::Mode, w)
                    .typ()
                    .upper
                    .clone();
                let old = new_standard_typ(
                    IK_TYP_MODE,
                    AttrCollection::new(),
                    inst_cluster(&up, &args, bvn),
                    w,
                    args,
                );
                let sample = new_var_trm(IK_TRM_BOUND, 1);
                new_univ(old, new_qual_frm(sample, self.it_typ().clone()))
            }
            b'K' => {
                let n = self.last_ext(NotationKind::Functor).prim_types.len() as i32;
                let args = self.loci_list(n);
                let sample = new_func_trm(self.d.which_one, args);
                new_qual_frm(sample, self.it_typ().clone())
            }
            _ => panic!("RunTimeError 2005"),
        }
    }

    /// Compatibility
    fn compatibility(&mut self, ff: u8) -> Frm {
        if self.d.definiens.is_none() || self.d.def_args_error || self.d.which_one == 0 {
            return new_incor_frm();
        }
        let w = self.d.which_one;
        let args = std::mem::take(&mut self.d.definiendum_args);
        let bvn = self.k.bound_var_nbr;
        let definiendum = match ff {
            b'M' => {
                // PASCAL-ERROR 16: Pascal took all arguments here and for 'R'
                let n = self.k.tabs.at(ConstructorsKind::Mode, w).primaries.len();
                let args = renew_args(n, args);
                let up = &self.it_typ().upper;
                let cl = inst_cluster(up, &args, bvn);
                new_qual_frm(
                    new_it_trm(),
                    new_standard_typ(IK_TYP_MODE, AttrCollection::new(), cl, w, args),
                )
            }
            b'K' => {
                let n = self.k.tabs.at(ConstructorsKind::Functor, w).primaries.len();
                new_eq_frm(
                    &self.k.tabs,
                    new_it_trm(),
                    new_func_trm(w, renew_args(n, args)),
                )
            }
            b'R' => {
                let n = self
                    .k
                    .tabs
                    .at(ConstructorsKind::Predicate, w)
                    .primaries
                    .len();
                new_pred_frm(IK_FRM_PRED, w, renew_args(n, args), 0)
            }
            b'V' => {
                let n = self
                    .k
                    .tabs
                    .at(ConstructorsKind::Attribute, w)
                    .primaries
                    .len();
                new_pred_frm(IK_FRM_ATTR, w, renew_args(n, args), 0)
            }
            _ => panic!("RunTimeError 2006"),
        };
        let tabs = &self.k.tabs;
        let def = self.d.definiens.as_ref().unwrap();
        let part_bicond = |f: &Frm| new_bicond(cp_frm(&definiendum), cp_frm(f));
        let mut oth = new_verum();
        let mut c = new_verum();
        for p in &def.partial_definientia {
            if def.otherwise.is_some() {
                oth = new_conj(oth, new_neg_dis(cp_frm(&p.guard)));
            }
            let l = match def.def_sort {
                b'm' => part_frm(&p.part_definiens).clone(),
                b'e' => new_eq_frm(tabs, new_it_trm(), part_trm(&p.part_definiens).clone()),
                _ => panic!("RunTimeError 2503"),
            };
            c = new_conj(c, new_impl(cp_frm(&p.guard), part_bicond(&l)));
        }
        if let Some(o) = &def.otherwise {
            let l = match def.def_sort {
                b'm' => part_frm(o).clone(),
                b'e' => new_eq_frm(tabs, new_it_trm(), part_trm(o).clone()),
                _ => panic!("RunTimeError 2504"),
            };
            c = new_conj(c, new_impl(oth, part_bicond(&l)));
        }
        if ff == b'K' || ff == b'M' {
            within_frm(&mut c, &mut change_bound_and_it);
            c = new_univ(self.it_typ().clone(), c);
        }
        c
    }

    /// Consistency
    fn consistency(&mut self, ff: u8) -> Frm {
        let Some(def) = self.d.definiens.as_ref() else {
            return new_incor_frm();
        };
        assert!(!def.partial_definientia.is_empty(), "MizAssert 2522");
        let tabs = &self.k.tabs;
        let mut c = new_verum();
        let parts = &def.partial_definientia;
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                let c2 = new_conj(cp_frm(&parts[i].guard), cp_frm(&parts[j].guard));
                let (f1, f2) = match def.def_sort {
                    b'm' => (
                        cp_frm(part_frm(&parts[i].part_definiens)),
                        cp_frm(part_frm(&parts[j].part_definiens)),
                    ),
                    b'e' => (
                        new_eq_frm(
                            tabs,
                            new_it_trm(),
                            part_trm(&parts[i].part_definiens).clone(),
                        ),
                        new_eq_frm(
                            tabs,
                            new_it_trm(),
                            part_trm(&parts[j].part_definiens).clone(),
                        ),
                    ),
                    _ => panic!("RunTimeError 2505"),
                };
                c = new_conj(c, new_impl(c2, new_bicond(f1, f2)));
            }
        }
        if ff == b'M' || ff == b'K' {
            within_frm(&mut c, &mut change_bound_and_it);
            c = new_univ(self.it_typ().clone(), c);
        }
        c
    }

    /// Existence
    fn existence(&mut self) -> Frm {
        let Some(def) = self.d.definiens.as_ref() else {
            return new_incor_frm();
        };
        let it = self.it_typ();
        let part_ex_cond = |f: &Frm| {
            let mut f = cp_frm(f);
            if f.sort != IK_ERROR {
                within_frm(&mut f, &mut change_bound_and_it);
                f = new_exis(it.clone(), f);
            }
            f
        };
        let mut oth = new_verum();
        let mut c = new_verum();
        for p in &def.partial_definientia {
            if def.otherwise.is_some() {
                oth = new_conj(oth, new_neg_dis(cp_frm(&p.guard)));
            }
            c = new_conj(
                c,
                new_impl(cp_frm(&p.guard), part_ex_cond(part_frm(&p.part_definiens))),
            );
        }
        if let Some(o) = &def.otherwise {
            c = new_conj(c, new_impl(oth, part_ex_cond(part_frm(o))));
        }
        c
    }

    /// CoherenceEq
    fn coherence_eq(&mut self) -> Frm {
        let Some(def) = self.d.definiens.as_ref() else {
            return new_incor_frm();
        };
        assert!(def.def_sort == b'e', "MizAssert 2598");
        let it = self.it_typ();
        let mut oth = new_verum();
        let mut c = new_verum();
        for p in &def.partial_definientia {
            if def.otherwise.is_some() {
                oth = new_conj(oth, new_neg_dis(cp_frm(&p.guard)));
            }
            c = new_conj(
                c,
                new_impl(
                    cp_frm(&p.guard),
                    new_qual_frm(part_trm(&p.part_definiens).clone(), it.clone()),
                ),
            );
        }
        if let Some(o) = &def.otherwise {
            c = new_conj(
                c,
                new_impl(oth, new_qual_frm(part_trm(o).clone(), it.clone())),
            );
        }
        c
    }

    /// Uniqueness
    fn uniqueness(&mut self) -> Frm {
        let Some(def) = self.d.definiens.as_ref() else {
            return new_incor_frm();
        };
        let tabs = &self.k.tabs;
        let mut oth = new_verum();
        let mut c = new_verum();
        for p in &def.partial_definientia {
            if def.otherwise.is_some() {
                oth = new_conj(oth, new_neg_dis(new_guard(&p.guard)));
            }
            c = new_conj(
                c,
                new_impl(
                    new_guard(&p.guard),
                    part_uni_cond(tabs, part_frm(&p.part_definiens)),
                ),
            );
        }
        if let Some(o) = &def.otherwise {
            c = new_conj(c, new_impl(oth, part_uni_cond(tabs, part_frm(o))));
        }
        let t = self.it_typ().clone();
        new_univ(t.clone(), new_univ(t, c))
    }

    /// Correctness
    fn correctness(&mut self) {
        while self.k.cur_kind() == b'Y' {
            let nr = self.k.cur_nr() as usize;
            self.k.in_pos();
            let f = self
                .d
                .corr_cond
                .get(nr)
                .cloned()
                .flatten()
                .unwrap_or_else(|| panic!("MizAssert 2514"));
            self.rep.o.el_start0(NR_2_CORR_EL[nr]);
            self.justify(0, 0, &f);
            if nr != 0 {
                self.d.corr_cond[nr] = None;
            }
            self.rep.o.el_end(NR_2_CORR_EL[nr]);
        }
        if self.k.cur_kind() == IK_ITM_CORRECTNESS {
            self.rep.o.el_start0(EL_CORRECTNESS);
            self.k.in_pos();
            let mut c = new_verum();
            for (k, el) in NR_2_CORR_EL.iter().enumerate().skip(1) {
                if let Some(f) = self.d.corr_cond[k].clone() {
                    // NewConj(cFrm, gCorrCond[k]) shares (and may change)
                    // gCorrCond[k]; Out_Formula writes it afterwards
                    let (nc, shown) = conj_and_show(c, f);
                    c = nc;
                    self.rep.o.el_start0(el);
                    self.rep.out_formula(&shown);
                    self.rep.o.el_end(el);
                }
            }
            self.justify(0, 0, &c);
            self.rep.o.el_end(EL_CORRECTNESS);
        }
    }

    // -----------------------------------------------------------------
    // Definiens

    /// CheckLocConst over a term
    fn check_loc_const_trm(&mut self, t: &Trm) -> bool {
        let mut err = false;
        let mut t = t.clone();
        let (fv, dem_base) = (&self.k.fixed_var, self.k.g.dem_base);
        within_trm(&mut t, &mut |t| {
            if t.sort == IK_TRM_CONSTANT {
                let nr = t.var_nr();
                if fv[nr as usize].skel_const_nr == 0 && nr > dem_base {
                    err = true;
                }
            }
        });
        err
    }

    /// CheckLocConstInDefiniens: gConstErr
    fn check_loc_const_in_definiens(&mut self, def: &Def) -> bool {
        let mut err = false;
        let check_part = |a: &mut Analyzer, p: &DefPart, e: i32| match (def.def_sort, p) {
            (b'm', DefPart::Frm(f)) => a.check_loc_const_frm(f),
            (b'e', DefPart::Trm(t)) => a.check_loc_const_trm(t),
            _ => panic!("RunTimeError {e}"),
        };
        for p in &def.partial_definientia {
            err |= check_part(self, &p.part_definiens, 2506);
            err |= self.check_loc_const_frm(&p.guard);
        }
        if let Some(o) = &def.otherwise {
            err |= check_part(self, o, 2507);
        }
        err
    }

    /// AnalyzeSnt
    fn analyze_snt(&mut self, e: &Exp, neg: bool) -> Frm {
        self.k.bound_var_nbr = 0;
        let f = self.k.analyze_frm(e);
        if neg {
            new_neg_dis(f)
        } else {
            f
        }
    }

    /// AnalyzeTerm
    fn analyze_term(&mut self, e: &Exp) -> Trm {
        self.k.bound_var_nbr = 0;
        let t = self.k.analyze_trm(e);
        Self::strip_qua(t)
    }

    /// ReadDefiniens (aPrim: the pattern's argument types, fType: the
    /// type of it)
    fn read_definiens(&mut self, negate: bool, prim: &[Typ], typ: Option<&Typ>) {
        self.d.def_node.means_occurs = b' ';
        self.d.def_node.specified = false;
        self.d.definiens = None;
        let kind = self.k.cur_kind();
        if kind != b'm' && kind != b'e' {
            return;
        }
        self.d.def_node.means_occurs = kind;
        self.k.in_word();
        let lab_id = self.k.in_int();
        let len = self.d.def_node.length as usize;
        self.d.def_node.primaries = prim[..len].to_vec();
        if let Some(t) = typ {
            self.d.def_node.specified = true;
            let mut t = self.k.tabs.adjusted_type(t);
            self.k.typ_to_loci(&mut t);
            self.d.def_node.primaries.push(t);
        }
        self.d.def_node.lab_nr = self.k.cur_nr();
        self.d.def_node.lab_id = lab_id;
        self.d.def_node.pos2 = self.k.in_pos();
        self.k.in_word();
        let def_sort = self.k.cur_kind();
        let mut parts: Vec<(Exp, Exp)> = Vec::new();
        self.k.in_word();
        while self.k.cur_kind() != b';' {
            let pd = match def_sort {
                b'm' => self.k.load_formula(),
                b'e' => self.k.load_term(),
                _ => panic!("RunTimeError 2508"),
            };
            let g = self.k.load_formula();
            parts.push((pd, g));
            self.k.in_word();
        }
        self.k.in_word();
        let otherwise = match self.k.cur_kind() {
            b'n' => None,
            b'o' => Some(match def_sort {
                b'm' => self.k.load_formula(),
                b'e' => self.k.load_term(),
                _ => panic!("RunTimeError 2509"),
            }),
            _ => panic!("RunTimeError 2520"),
        };
        let mut partial = Vec::new();
        for (pd, g) in &parts {
            let p = match def_sort {
                b'm' => DefPart::Frm(self.analyze_snt(pd, negate)),
                b'e' => DefPart::Trm(self.analyze_term(pd)),
                _ => panic!("RunTimeError 2519"),
            };
            let guard = self.analyze_snt(g, false);
            partial.push(PartDef {
                part_definiens: p,
                guard,
            });
        }
        let otherwise = otherwise.map(|o| match def_sort {
            b'm' => DefPart::Frm(self.analyze_snt(&o, negate)),
            b'e' => DefPart::Trm(self.analyze_term(&o)),
            _ => panic!("RunTimeError 2510"),
        });
        let def = Def {
            def_sort,
            partial_definientia: partial,
            otherwise,
        };
        self.const_err = self.check_loc_const_in_definiens(&def);
        self.d.definiens = Some(def);
        if self.const_err {
            self.k.err_imm(69);
            self.d.definiens = Some(new_incor_def());
        }
        let kind = self.d.def_node.kind;
        if !self
            .d
            .definiens
            .as_ref()
            .unwrap()
            .partial_definientia
            .is_empty()
        {
            self.d.corr_cond[SY_CONSISTENCY] = Some(self.consistency(kind));
        }
        if self.d.redef {
            self.d.corr_cond[SY_COMPATIBILITY] = Some(self.compatibility(kind));
        }
        self.k.in_word();
    }

    /// The length of the chain g.LastEntry
    fn chain_len(&self) -> usize {
        let mut n = 0;
        let mut e = self.k.g.last_entry.as_deref();
        while let Some(r) = e {
            n += 1;
            e = r.previous.as_deref();
        }
        n
    }

    /// The entries of the chain from the one that was g.LastEntry when it
    /// had `len` entries (nPrefix), down to the first
    fn prefix_entries(&self, len: usize) -> Vec<&RsnRec> {
        let mut skip = self.chain_len() - len;
        let mut res = Vec::new();
        let mut e = self.k.g.last_entry.as_deref();
        while let Some(r) = e {
            if skip > 0 {
                skip -= 1;
            } else {
                res.push(r);
            }
            e = r.previous.as_deref();
        }
        res
    }

    /// DefNode.Init
    fn new_def_node(
        &self,
        means_occurs: u8,
        kind: u8,
        lab: i32,
        lab_id: i32,
        def: Option<Def>,
        prefix_len: usize,
    ) -> DefNode {
        let mut sk_it = self.k.g.gen_count;
        if kind != b'R' && kind != b'V' {
            sk_it += 1;
        }
        DefNode {
            means_occurs,
            constr_kind: self.d.def_node.kind,
            constr_nr: self.d.which_one,
            sk_it,
            sk_id: lab,
            sk_lab_id: lab_id,
            sk_var_nbr: self.k.g.var_nbr,
            ddef: def,
            prefix_len,
            essentials: self.d.essentials.clone(),
            primary_list: self.d.def_node.primaries.clone(),
        }
    }

    /// WriteDefiniens
    fn write_definiens(&mut self) {
        if self.d.def_node.means_occurs != b' ' {
            let mut e = Vec::new();
            for k in self.d.superfluous + 1..=self.d.def_node.length {
                e.push(k);
            }
            if self.d.def_node.specified {
                e.push(self.d.def_node.length + 1);
            }
            self.d.essentials = e;
            let n = self.new_def_node(
                self.d.def_node.means_occurs,
                self.d.def_node.kind,
                self.d.def_node.lab_nr,
                self.d.def_node.lab_id,
                self.d.definiens.clone(),
                self.chain_len(),
            );
            self.d.definition_list.push(n);
        }
    }
}

/// MAttrCollection.ClearPids
fn clear_pids(c: &mut AttrCollection) {
    for a in c.items.iter_mut() {
        if a.patt_nr > 0 {
            a.patt_nr = 0;
        }
    }
}

/// cFrm:=NewConj(cFrm, gCorrCond[k]) followed by Out_Formula(gCorrCond[k])
/// in Correctness: the formula written is the object gCorrCond[k] as
/// NewConj leaves it. When gCorrCond[k] is a conjunction and cFrm is not,
/// NewConj inserts cFrm into it. When cFrm is a conjunction and
/// gCorrCond[k] a conjunction or verum, NewConj disposes gCorrCond[k]
/// (see PORTING_NOTES.md: a disposed conjunction is written as an empty
/// one, a disposed verum as verum).
fn conj_and_show(c: Frm, f: Frm) -> (Frm, Frm) {
    match c.sort {
        IK_ERROR => (new_incor_frm(), f),
        IK_FRM_VERUM => (f.clone(), f),
        IK_FRM_CONJ => {
            let shown = match f.sort {
                IK_FRM_CONJ => new_conj_frm_obj(Vec::new()),
                _ => f.clone(),
            };
            (new_conj(c, f), shown)
        }
        _ => {
            let r = new_conj(c, f.clone());
            let shown = if f.sort == IK_FRM_CONJ { r.clone() } else { f };
            (r, shown)
        }
    }
}

// ---------------------------------------------------------------------
// Patterns

impl Analyzer {
    /// ReadPattern: the format number and the visible arguments
    fn read_pattern(&mut self) -> (i32, Vec<i32>) {
        let form_nr = self.k.cur_nr();
        self.k.in_pos();
        let mut visible = Vec::new();
        self.k.in_word();
        while self.k.cur_kind() != b';' {
            visible.push(self.k.cur_nr());
            self.k.in_word();
        }
        (form_nr, visible)
    }

    /// AbsNotatNr
    fn abs_notat_nr(&self, nk: NotationKind) -> i32 {
        let i = nk.index();
        1 + self.k.notat[i].len() as i32 + self.k.notat_ext[i].len() as i32
            - self.k.notat_base[i] as i32
    }

    /// PatternObj.Init
    fn new_pattern(&self, nk: NotationKind) -> Pattern {
        Pattern {
            kind: nk,
            article: self.d.article_id.clone(),
            abs_nr: self.abs_notat_nr(nk),
            form_nr: 0,
            rconstr_kind: IK_ERROR,
            rconstr_nr: 0,
            redef_nr: 0,
            prim_types: Vec::new(),
            visible: Vec::new(),
            antonymic: false,
            expansion: None,
        }
    }

    /// gPrimaries[1..dPrimLength], copied
    fn prim_types(&self) -> Vec<Typ> {
        (1..=self.d.d_prim_length)
            .map(|k| self.prim(k).clone())
            .collect()
    }

    /// GetPattern
    fn get_pattern(&mut self, nk: NotationKind) -> Pattern {
        let mut p = self.new_pattern(nk);
        let (form_nr, visible) = self.read_pattern();
        p.form_nr = form_nr;
        p.visible = visible;
        p.prim_types = self.prim_types();
        for k in 0..p.visible.len() {
            if p.visible[k] != 0 {
                p.visible[k] = self.k.fixed_var[p.visible[k] as usize].skel_const_nr;
            } else {
                p.visible[k] = 0;
                p.form_nr = 0;
            }
        }
        p
    }

    /// InitAccess
    fn init_access(&mut self) {
        self.d.loci_occ.iter_mut().for_each(|x| *x = false);
    }

    /// CheckAccess
    fn check_access(&mut self, p: &mut Pattern) {
        self.init_access();
        if p.form_nr != 0 {
            for &v in &p.visible {
                if v != 0 {
                    self.d.loci_occ[v as usize] = true;
                }
            }
            for i in (0..p.prim_types.len()).rev() {
                if p.prim_types[i].sort == IK_ERROR {
                    p.form_nr = 0;
                    return;
                }
                if !self.d.loci_occ[i + 1] {
                    p.form_nr = 0;
                    self.k.err_imm(100);
                    return;
                }
                mark_loci_typ(&mut self.d.loci_occ, &p.prim_types[i]);
            }
        }
    }

    /// InitLociForCluster
    fn init_loci_for_cluster(&mut self, c: &AttrCollection) {
        let mut c = c.clone();
        self.k.cluster_to_loci(&mut c);
        let occ = &mut self.d.loci_occ;
        within_attr_coll(&mut c, &mut |x| {
            if x.sort == IK_TRM_LOCUS {
                occ[x.var_nr() as usize] = true;
            }
        });
    }

    /// The common part of AllLociAccessibleInTyp/Trm, after the object's
    /// loci are marked
    fn all_loci_accessible(&mut self, list: &[Typ]) -> bool {
        for i in (0..list.len()).rev() {
            if list[i].sort == IK_ERROR || !self.d.loci_occ[i + 1] {
                return false;
            }
            mark_loci_typ(&mut self.d.loci_occ, &list[i]);
        }
        true
    }

    /// AllLociAccessibleInTyp
    fn all_loci_accessible_in_typ(&mut self, list: &[Typ], t: &Typ) -> bool {
        let mut t = t.clone();
        self.k.typ_to_loci(&mut t);
        mark_loci_typ(&mut self.d.loci_occ, &t);
        self.all_loci_accessible(list)
    }

    /// AllLociAccessibleInTrm
    fn all_loci_accessible_in_trm(&mut self, list: &[Typ], t: &Trm) -> bool {
        let mut t = t.clone();
        self.k.trm_to_loci(&mut t);
        let occ = &mut self.d.loci_occ;
        within_trm(&mut t, &mut |x| {
            if x.sort == IK_TRM_LOCUS {
                occ[x.var_nr() as usize] = true;
            }
        });
        self.all_loci_accessible(list)
    }

    /// CreateConstList
    fn create_const_list(&self, visible: &[i32]) -> TrmList {
        visible
            .iter()
            .map(|&v| new_var_trm(IK_TRM_CONSTANT, self.d.const_nr[v as usize]))
            .collect()
    }

    /// CreateTrmList (None: InCorrTrmList)
    fn create_trm_list(visible: &[i32]) -> Option<TrmList> {
        let mut l = Vec::new();
        for &v in visible.iter().rev() {
            if v == 0 {
                return None;
            }
            l.insert(0, new_var_trm(IK_TRM_CONSTANT, v));
        }
        Some(l)
    }

    /// The search of the redefinitions and notations: the last pattern
    /// of Notat[nk] with the format, not a redefinition (OriginalNr 0) and
    /// whose arguments fit the constants of `visible`. Gives its index
    /// (the loop variable K) or None (the loop ran out).
    fn find_redefined(
        &mut self,
        nk: NotationKind,
        c: ConstructorsKind,
        form_nr: i32,
        visible: &[i32],
    ) -> Option<usize> {
        let args = self.create_const_list(visible);
        for k in (0..self.k.notat[nk.index()].len()).rev() {
            let p = &self.k.notat[nk.index()][k];
            if self.k.tabs.original_nr(c, p.rconstr_nr) != 0 || p.form_nr != form_nr {
                continue;
            }
            let (pt, vis) = (p.prim_types.clone(), p.visible.clone());
            if self.k.check_types(&pt, &vis, &args) {
                return Some(k);
            }
        }
        None
    }

    /// The pattern of Notat[nk] number k
    fn notat_at(&self, nk: NotationKind, k: usize) -> &Pattern {
        &self.k.notat[nk.index()][k]
    }

    /// gProperties:=[]; nFirstArg:=0; nSecondArg:=0
    fn clear_properties(&mut self) {
        self.d.properties = PropertiesRec::default();
    }

    /// The redefined predicate or functor found: gWhichOne (the original
    /// if `original`), gSuperfluous and gProperties (shifted)
    fn take_redefined(&mut self, c: ConstructorsKind, nk: NotationKind, k: usize, original: bool) {
        let rnr = self.notat_at(nk, k).rconstr_nr;
        let n = self.notat_at(nk, k).prim_types.len() as i32;
        if self.compatible_args(n) {
            let w = if original && self.k.tabs.original_nr(c, rnr) != 0 {
                self.k.tabs.original_nr(c, rnr)
            } else {
                rnr
            };
            // RedefFuncPattern computes gSuperfluous from rConstr.Nr,
            // RedefPredPattern from gWhichOne: the same constructor here
            self.d.superfluous =
                self.d.d_prim_length - self.k.tabs.at(c, rnr).primaries.len() as i32;
            self.d.which_one = w;
            if c == ConstructorsKind::Predicate {
                self.d.superfluous =
                    self.d.d_prim_length - self.k.tabs.at(c, w).primaries.len() as i32;
            }
            self.d.properties = self.k.tabs.at(c, w).get_properties();
            self.d.properties.first_arg += self.d.superfluous;
            self.d.properties.second_arg += self.d.superfluous;
        }
    }

    /// DefPredPattern
    fn def_pred_pattern(&mut self) {
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(NotationKind::Predicate);
        self.check_access(&mut p);
        self.k.notat_ext[NotationKind::Predicate.index()].push(p);
        self.k.in_word();
        self.last_ext(NotationKind::Predicate).rconstr_kind = IK_FRM_PRED;
        self.clear_properties();
        self.d.redef_antonym = false;
        self.d.def_node.kind = b'R';
        let pt = self.last_ext(NotationKind::Predicate).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        self.read_definiens(false, &pt, None);
    }

    /// RedefPredPattern
    fn redef_pred_pattern(&mut self) {
        self.d.redef = true;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(NotationKind::Predicate);
        self.check_access(&mut p);
        self.k.notat_ext[NotationKind::Predicate.index()].push(p);
        self.k.in_word();
        self.clear_properties();
        self.d.redef_antonym = false;
        self.k.subst = empty_subst();
        let nk = NotationKind::Predicate;
        self.last_ext(nk).rconstr_kind = IK_FRM_PRED;
        let (form_nr, vis) = (self.last_ext(nk).form_nr, self.last_ext(nk).visible.clone());
        if form_nr != 0 {
            match self.find_redefined(nk, ConstructorsKind::Predicate, form_nr, &vis) {
                Some(k) => {
                    if self.notat_at(nk, k).antonymic {
                        self.d.redef_antonym = true;
                    }
                    self.take_redefined(ConstructorsKind::Predicate, nk, k, false);
                }
                None => self.k.err_imm(112),
            }
        }
        self.k.subst = empty_subst();
        self.d.def_node.kind = b'R';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        let ra = self.d.redef_antonym;
        self.read_definiens(ra, &pt, None);
    }

    /// The loop variable K after the search of NotatPredPattern and the
    /// like: the index found; after a loop that ran out, its final value
    /// 0 (-1 for an empty list); without a loop (format 0) it is not
    /// initialized in Pascal (here 0)
    fn notat_k(found: Option<usize>, ran: bool, count: usize) -> i32 {
        match found {
            Some(k) => k as i32,
            None if ran && count == 0 => -1,
            None => 0,
        }
    }

    /// NotatPredPattern
    fn notat_pred_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Predicate;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        let synonym = self.k.cur_kind() == IK_MSC_SYNONYM;
        self.k.in_pos();
        self.k.in_word();
        let mut origin = self.get_pattern(nk);
        self.check_access(&mut origin);
        self.k.in_word();
        self.clear_properties();
        self.d.redef_antonym = false;
        self.k.subst = empty_subst();
        origin.rconstr_kind = IK_FRM_PRED;
        let mut found = None;
        if origin.form_nr != 0 {
            found = self.find_redefined(
                nk,
                ConstructorsKind::Predicate,
                origin.form_nr,
                &origin.visible,
            );
            match found {
                Some(k) => {
                    if self.notat_at(nk, k).antonymic {
                        self.d.redef_antonym = true;
                    }
                    self.take_redefined(ConstructorsKind::Predicate, nk, k, true);
                }
                None => self.k.err_imm(112),
            }
        }
        let kk = Self::notat_k(found, origin.form_nr != 0, self.k.notat[nk.index()].len());
        let (w, ra) = (self.d.which_one, self.d.redef_antonym);
        let p = self.last_ext(nk);
        p.rconstr_kind = IK_FRM_PRED;
        p.rconstr_nr = w;
        p.antonymic = synonym == ra;
        p.redef_nr = kk + 1;
        self.k.subst = empty_subst();
        self.d.def_node.kind = b'R';
        self.d.def_node.length = origin.prim_types.len() as i32;
        self.read_definiens(ra, &origin.prim_types, None);
    }

    /// InsertPredicate
    fn insert_predicate(&mut self) {
        let c = ConstructorsKind::Predicate;
        let abs = 1 + self.k.tabs.constr[c.index()].len() as i32 - self.d.constr_base[c.index()];
        let pt = self.last_ext(NotationKind::Predicate).prim_types.clone();
        let mut con = self
            .k
            .constr_for_pattern(c, abs, &self.d.article_id, &pt, None);
        con.set_properties(self.d.properties);
        con.set_redef(self.d.which_one, self.d.superfluous);
        self.d.which_one = self.k.tabs.constr[c.index()].len() as i32;
        self.rep.out_constructor(&con, self.d.which_one);
        self.k.tabs.constr[c.index()].push(con);
    }

    /// DefPredTail
    fn def_pred_tail(&mut self) {
        let (w, ra) = (self.d.which_one, self.d.redef_antonym);
        let p = self.last_ext(NotationKind::Predicate);
        p.rconstr_nr = w;
        p.antonymic = ra;
    }

    /// DefAttrTail
    fn def_attr_tail(&mut self) {
        let (w, ra) = (self.d.which_one, self.d.redef_antonym);
        let p = self.last_ext(NotationKind::Attribute);
        p.rconstr_nr = w;
        p.antonymic = ra;
    }

    /// Specification
    fn specification(&mut self) {
        self.d.specified = self.k.cur_kind() == IK_MSC_SPECIFICATION;
        if self.d.specified {
            self.k.fraenkel_term_allowed = false;
            self.k.it_typ = Some(self.read_type());
            self.k.fraenkel_term_allowed = true;
            self.k.in_word();
        } else {
            self.k.it_typ = Some(self.any_typ.clone());
        }
    }

    /// DefFuncPattern
    fn def_func_pattern(&mut self) {
        let nk = NotationKind::Functor;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        self.last_ext(nk).rconstr_kind = IK_TRM_FUNCTOR;
        self.specification();
        self.clear_properties();
        self.d.def_node.kind = b'K';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        let it = self.it_typ().clone();
        self.read_definiens(false, &pt, Some(&it));
        if self.d.def_node.means_occurs == b'e' {
            self.d.corr_cond[SY_COHERENCE] = Some(self.coherence_eq());
        } else {
            self.d.corr_cond[SY_EXISTENCE] = Some(self.existence());
            self.d.corr_cond[SY_UNIQUENESS] = Some(self.uniqueness());
        }
    }

    /// RedefSpecification
    /// RedefSpecification (fType: the type of the constructor gWhichOne
    /// of the kind `c`)
    fn redef_specification(&mut self, c: ConstructorsKind, err: i32) {
        if self.d.which_one == 0 {
            self.specification();
            return;
        }
        let typ = &self.k.tabs.at(c, self.d.which_one).typ().clone();
        self.d.specified = self.k.cur_kind() == IK_MSC_SPECIFICATION;
        if self.d.specified {
            let it = self.read_type();
            self.k.it_typ = Some(it.clone());
            self.k.in_word();
            if it.sort != IK_ERROR {
                let mut l = typ.clone();
                self.to_const_typ(&mut l);
                if !self.k.tabs.is_wider_than(&l, it, self.k.bound_var_nbr) {
                    self.k.err_imm(err);
                }
            }
            return;
        }
        let mut it = typ.clone();
        self.to_const_typ(&mut it);
        self.k.it_typ = Some(it);
    }

    /// RedefFuncPattern
    fn redef_func_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Functor;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        self.k.subst = empty_subst();
        self.clear_properties();
        self.last_ext(nk).rconstr_kind = IK_TRM_FUNCTOR;
        let (form_nr, vis) = (self.last_ext(nk).form_nr, self.last_ext(nk).visible.clone());
        if form_nr != 0 {
            match self.find_redefined(nk, ConstructorsKind::Functor, form_nr, &vis) {
                Some(k) => self.take_redefined(ConstructorsKind::Functor, nk, k, false),
                None => self.k.err_imm(113),
            }
        }
        self.k.subst = empty_subst();
        self.redef_specification(ConstructorsKind::Functor, 117);
        if self.d.specified {
            self.d.corr_cond[SY_COHERENCE] = Some(self.coherence(b'K'));
        }
        self.d.def_node.kind = b'K';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        let it = self.it_typ().clone();
        self.read_definiens(false, &pt, Some(&it));
    }

    /// NotatFuncPattern
    fn notat_func_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Functor;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        self.k.in_pos();
        self.k.in_word();
        let mut origin = self.get_pattern(nk);
        self.check_access(&mut origin);
        self.k.in_word();
        self.k.subst = empty_subst();
        self.clear_properties();
        origin.rconstr_kind = IK_TRM_FUNCTOR;
        let mut found = None;
        if origin.form_nr != 0 {
            found = self.find_redefined(
                nk,
                ConstructorsKind::Functor,
                origin.form_nr,
                &origin.visible,
            );
            match found {
                Some(k) => self.take_redefined(ConstructorsKind::Functor, nk, k, true),
                None => self.k.err_imm(113),
            }
        }
        let kk = Self::notat_k(found, origin.form_nr != 0, self.k.notat[nk.index()].len());
        self.k.subst = empty_subst();
        self.d.def_node.kind = b'K';
        let w = self.d.which_one;
        let p = self.last_ext(nk);
        p.rconstr_kind = IK_TRM_FUNCTOR;
        p.rconstr_nr = w;
        p.redef_nr = kk + 1;
        self.d.def_node.length = origin.prim_types.len() as i32;
        // ItTyp is nil here (dangling after a functor definition): no
        // definiens is read, so it is not used
        let it = self.k.it_typ.clone();
        self.read_definiens(false, &origin.prim_types, it.as_ref());
    }

    /// InsertFunctor
    fn insert_functor(&mut self) {
        let c = ConstructorsKind::Functor;
        let abs = 1 + self.k.tabs.constr[c.index()].len() as i32 - self.d.constr_base[c.index()];
        let pt = self.last_ext(NotationKind::Functor).prim_types.clone();
        let it = self.it_typ().clone();
        let mut con = self
            .k
            .constr_for_pattern(c, abs, &self.d.article_id, &pt, Some(&it));
        con.set_properties(self.d.properties);
        con.set_redef(self.d.which_one, self.d.superfluous);
        self.d.which_one = self.k.tabs.constr[c.index()].len() as i32;
        self.rep.out_constructor(&con, self.d.which_one);
        self.k.tabs.constr[c.index()].push(con);
    }

    /// DefFuncTail
    fn def_func_tail(&mut self) {
        let w = self.d.which_one;
        self.last_ext(NotationKind::Functor).rconstr_nr = w;
    }

    /// CreateLociList
    fn create_loci_list(&self, low: i32, up: i32) -> Vec<Typ> {
        (low..=up).map(|k| self.prim(k).clone()).collect()
    }

    /// DefModePattern
    fn def_mode_pattern(&mut self) {
        let nk = NotationKind::Mode;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        let p = self.last_ext(nk);
        p.rconstr_kind = IK_TYP_MODE;
        p.expansion = None;
        self.specification();
        if self.it_typ().sort == IK_ERROR {
            self.k.it_typ = Some(self.any_typ.clone());
        }
        self.clear_properties();
        self.d.def_node.kind = b'M';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        let it = self.it_typ().clone();
        self.read_definiens(false, &pt, Some(&it));
        self.d.corr_cond[SY_EXISTENCE] = Some(self.existence());
    }

    /// The mode found by RedefModePattern/NotatModePattern
    fn take_redefined_mode(&mut self, k: usize, original: bool) {
        let nk = NotationKind::Mode;
        if self.notat_at(nk, k).expansion.is_some() {
            self.k.err_imm(134);
            return;
        }
        let rnr = self.notat_at(nk, k).rconstr_nr;
        let n = self.notat_at(nk, k).prim_types.len() as i32;
        if self.compatible_args(n) {
            let mut w = rnr;
            if original && self.k.tabs.original_nr(ConstructorsKind::Mode, rnr) != 0 {
                w = self.k.tabs.original_nr(ConstructorsKind::Mode, rnr);
            }
            self.d.which_one = w;
            self.d.superfluous = self.d.d_prim_length
                - self.k.tabs.at(ConstructorsKind::Mode, w).primaries.len() as i32;
        }
    }

    /// The search of RedefModePattern/NotatModePattern (the format is
    /// compared first; no difference, the comparisons have no effects)
    fn find_redefined_mode(
        &mut self,
        form_nr: i32,
        visible: &[i32],
        original: bool,
    ) -> Option<usize> {
        let found =
            self.find_redefined(NotationKind::Mode, ConstructorsKind::Mode, form_nr, visible);
        match found {
            Some(k) => self.take_redefined_mode(k, original),
            None => self.k.err_imm(114),
        }
        found
    }

    /// RedefModePattern
    fn redef_mode_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Mode;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        self.k.subst = empty_subst();
        self.clear_properties();
        let p = self.last_ext(nk);
        p.expansion = None;
        p.rconstr_kind = IK_TYP_MODE;
        let (form_nr, vis) = (p.form_nr, p.visible.clone());
        if form_nr != 0 {
            self.find_redefined_mode(form_nr, &vis, false);
        }
        self.k.subst = empty_subst();
        self.redef_specification(ConstructorsKind::Mode, 118);
        if self.it_typ().sort == IK_ERROR {
            self.k.it_typ = Some(self.any_typ.clone());
            self.d.which_one = 0;
        }
        if self.d.specified {
            self.d.corr_cond[SY_COHERENCE] = Some(self.coherence(b'M'));
        }
        self.d.def_node.kind = b'M';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        let it = self.it_typ().clone();
        self.read_definiens(false, &pt, Some(&it));
    }

    /// NotatModePattern
    fn notat_mode_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Mode;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.in_word();
        self.k.in_pos();
        self.k.in_word();
        let mut origin = self.get_pattern(nk);
        self.check_access(&mut origin);
        self.k.subst = empty_subst();
        origin.expansion = None;
        origin.rconstr_kind = IK_TYP_MODE;
        let mut found = None;
        if origin.form_nr != 0 {
            found = self.find_redefined_mode(origin.form_nr, &origin.visible, true);
        }
        let kk = Self::notat_k(found, origin.form_nr != 0, self.k.notat[nk.index()].len());
        self.k.subst = empty_subst();
        self.redef_specification(ConstructorsKind::Mode, 118);
        if self.it_typ().sort == IK_ERROR {
            self.k.it_typ = Some(self.any_typ.clone());
            self.d.which_one = 0;
        }
        self.d.def_node.kind = b'M';
        self.d.def_node.length = origin.prim_types.len() as i32;
        let it = self.it_typ().clone();
        self.read_definiens(false, &origin.prim_types, Some(&it));
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        let w = self.d.which_one;
        let p = self.last_ext(nk);
        p.expansion = None;
        p.rconstr_kind = IK_TYP_MODE;
        p.rconstr_nr = w;
        p.redef_nr = kk + 1;
    }

    /// InsertMode
    fn insert_mode(&mut self) {
        let c = ConstructorsKind::Mode;
        let abs = 1 + self.k.tabs.constr[c.index()].len() as i32 - self.d.constr_base[c.index()];
        let pt = self.last_ext(NotationKind::Mode).prim_types.clone();
        let it = self.it_typ().clone();
        let mut con = self
            .k
            .constr_for_pattern(c, abs, &self.d.article_id, &pt, Some(&it));
        con.set_properties(self.d.properties);
        let sethood = prop_bit(PropertyKind::Sethood);
        if self.k.tabs.constr[c.index()].len() > 1 {
            let tabs = &self.k.tabs;
            if (it.sort == IK_TYP_MODE && tabs.at(c, it.mod_nr).has_property(PropertyKind::Sethood))
                || (self.d.which_one != 0
                    && tabs
                        .at(c, self.d.which_one)
                        .has_property(PropertyKind::Sethood))
            {
                con.properties |= sethood;
            }
        }
        con.set_redef(self.d.which_one, self.d.superfluous);
        self.d.which_one = self.k.tabs.constr[c.index()].len() as i32;
        self.rep.out_constructor(&con, self.d.which_one);
        self.k.tabs.constr[c.index()].push(con);
    }

    /// DefExpandableMode
    fn def_expandable_mode(&mut self) {
        let nk = NotationKind::Mode;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        p.rconstr_kind = IK_TYP_MODE;
        p.rconstr_nr = 0;
        let mut e = self.read_type();
        if e.sort == IK_ERROR {
            e = self.any_typ.clone();
        }
        self.k.in_word();
        self.k.typ_to_loci(&mut e);
        p.expansion = Some(e);
        self.k.notat_ext[nk.index()].push(p);
    }

    /// DefPredAttributePattern
    fn def_pred_attribute_pattern(&mut self) {
        let nk = NotationKind::Attribute;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        self.d.redef_antonym = false;
        self.last_ext(nk).rconstr_kind = IK_FRM_ATTR;
        self.d.def_node.kind = b'V';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        self.read_definiens(false, &pt, None);
    }

    /// The attribute found by RedefPredAttributePattern/
    /// NotatPredAttributePattern
    fn take_redefined_attr(&mut self, k: usize, original: bool) {
        let nk = NotationKind::Attribute;
        let c = ConstructorsKind::Attribute;
        if self.notat_at(nk, k).antonymic {
            self.d.redef_antonym = true;
        }
        let rnr = self.notat_at(nk, k).rconstr_nr;
        let n = self.notat_at(nk, k).prim_types.len() as i32;
        if self.compatible_args(n) {
            self.d.superfluous =
                self.d.d_prim_length - self.k.tabs.at(c, rnr).primaries.len() as i32;
            let mut w = rnr;
            if original && self.k.tabs.original_nr(c, rnr) != 0 {
                w = self.k.tabs.original_nr(c, rnr);
            }
            self.d.which_one = w;
        }
    }

    /// RedefPredAttributePattern
    fn redef_pred_attribute_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Attribute;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.subst = empty_subst();
        self.k.in_word();
        self.d.redef_antonym = false;
        let p = self.last_ext(nk);
        p.rconstr_kind = IK_FRM_ATTR;
        let (form_nr, vis) = (p.form_nr, p.visible.clone());
        if form_nr != 0 {
            match self.find_redefined(nk, ConstructorsKind::Attribute, form_nr, &vis) {
                Some(k) => self.take_redefined_attr(k, false),
                None => self.k.err_imm(115),
            }
        }
        self.k.subst = empty_subst();
        self.d.def_node.kind = b'V';
        let pt = self.last_ext(nk).prim_types.clone();
        self.d.def_node.length = pt.len() as i32;
        let ra = self.d.redef_antonym;
        self.read_definiens(ra, &pt, None);
    }

    /// NotatPredAttributePattern
    fn notat_pred_attribute_pattern(&mut self) {
        self.d.redef = true;
        let nk = NotationKind::Attribute;
        self.k.in_pos();
        self.k.in_word();
        let mut p = self.get_pattern(nk);
        self.check_access(&mut p);
        self.k.notat_ext[nk.index()].push(p);
        self.k.in_word();
        let synonym = self.k.cur_kind() == IK_MSC_SYNONYM;
        self.k.in_word();
        self.k.in_pos();
        self.k.in_word();
        let mut origin = self.get_pattern(nk);
        self.check_access(&mut origin);
        self.k.subst = empty_subst();
        self.k.in_word();
        self.d.redef_antonym = false;
        origin.rconstr_kind = IK_FRM_ATTR;
        let mut found = None;
        if origin.form_nr != 0 {
            found = self.find_redefined(
                nk,
                ConstructorsKind::Attribute,
                origin.form_nr,
                &origin.visible,
            );
            match found {
                Some(k) => self.take_redefined_attr(k, true),
                None => self.k.err_imm(115),
            }
        }
        let kk = Self::notat_k(found, origin.form_nr != 0, self.k.notat[nk.index()].len());
        self.k.subst = empty_subst();
        self.d.def_node.kind = b'V';
        let (w, ra) = (self.d.which_one, self.d.redef_antonym);
        let p = self.last_ext(nk);
        p.rconstr_kind = IK_FRM_ATTR;
        p.rconstr_nr = w;
        p.redef_nr = kk + 1;
        p.antonymic = synonym == ra;
        self.d.def_node.length = origin.prim_types.len() as i32;
        self.read_definiens(ra, &origin.prim_types, None);
    }

    /// InsertPredAttribute
    fn insert_pred_attribute(&mut self) {
        let c = ConstructorsKind::Attribute;
        let abs = 1 + self.k.tabs.constr[c.index()].len() as i32 - self.d.constr_base[c.index()];
        let t = if self.d.prim_nbr > 0 {
            self.prim(self.d.prim_nbr).clone()
        } else {
            new_incor_typ()
        };
        let pt = self.last_ext(NotationKind::Attribute).prim_types.clone();
        let mut con = self
            .k
            .constr_for_pattern(c, abs, &self.d.article_id, &pt, Some(&t));
        con.set_redef(self.d.which_one, self.d.superfluous);
        self.d.which_one = self.k.tabs.constr[c.index()].len() as i32;
        self.rep.out_constructor(&con, self.d.which_one);
        self.k.tabs.constr[c.index()].push(con);
    }

    /// DefModeTail
    fn def_mode_tail(&mut self) {
        let w = self.d.which_one;
        self.last_ext(NotationKind::Mode).rconstr_nr = w;
    }
}

// ---------------------------------------------------------------------
// Properties

impl Analyzer {
    /// ChangeLociInProperty
    fn loci_in_property(&self, t: &mut Trm) {
        let d = &self.d;
        match t.sort {
            IK_TRM_BOUND => *t.var_nr_mut() += d.bound_inc,
            IK_TRM_CONSTANT => {
                let nr = t.var_nr();
                if nr == d.first_arg {
                    t.sort = IK_TRM_BOUND;
                    *t.var_nr_mut() = d.bound_for_first;
                } else if nr == d.second_arg {
                    t.sort = IK_TRM_BOUND;
                    *t.var_nr_mut() = d.bound_for_second;
                }
            }
            IK_TRM_IT => *t = new_var_trm(IK_TRM_BOUND, d.bound_for_it),
            _ => {}
        }
    }

    /// ChangeLociInPropertySethood
    fn loci_in_property_sethood(&self, t: &mut Trm) {
        match t.sort {
            IK_TRM_BOUND => *t.var_nr_mut() += self.d.bound_inc,
            IK_TRM_IT => *t = new_var_trm(IK_TRM_BOUND, self.d.bound_for_it),
            _ => {}
        }
    }

    fn frm_loci_in_property(&self, f: &mut Frm) {
        within_frm(f, &mut |t| self.loci_in_property(t));
    }

    /// PredProperty
    fn pred_property(&mut self, mut p: i32) {
        if self.d.redef_antonym {
            p = match p {
                2 => 3,
                3 => 2,
                7 => 8,
                8 => 7,
                p => p,
            };
        }
        self.d.properties.first_arg = self.d.visible1;
        self.d.properties.second_arg = self.d.visible2;
        self.d.properties.properties |= 1 << p;
    }

    /// FuncProperty
    fn func_property(&mut self, p: i32) {
        self.d.properties.first_arg = self.d.visible1;
        self.d.properties.second_arg = self.d.visible2;
        self.d.properties.properties |= 1 << p;
    }

    /// ModeProperty
    fn mode_property(&mut self, p: i32) {
        self.d.properties.first_arg = 0;
        self.d.properties.second_arg = 0;
        self.d.properties.properties |= 1 << p;
    }

    /// The status 4 of SetVisible1/2 becomes 1 when permissive or with an
    /// otherwise part (or no definiens)
    fn property_status_4(&mut self) {
        self.d.status_of_properties = 4;
        if self.d.non_permissive
            && self
                .d
                .definiens
                .as_ref()
                .is_none_or(|d| d.otherwise.is_some())
        {
            self.d.status_of_properties = 1;
        }
    }

    /// SetVisible2
    fn set_visible2(&mut self, ff: u8) {
        self.d.status_of_properties = 2;
        let vis = match ff {
            b'R' => self.last_ext(NotationKind::Predicate).visible.clone(),
            b'K' => self.last_ext(NotationKind::Functor).visible.clone(),
            _ => panic!("RunTimeError 2999"),
        };
        if vis.len() == 2 {
            self.d.status_of_properties = 3;
            self.d.visible1 = vis[0];
            self.d.visible2 = vis[1];
            if vis[0] == 0 || vis[1] == 0 {
                return;
            }
            self.d.first_arg = self.d.locus_as_const[vis[0] as usize];
            self.d.second_arg = self.d.locus_as_const[vis[1] as usize];
            if strict_eq_typ(
                &self.k.tabs,
                self.fixed_typ(self.d.first_arg),
                self.fixed_typ(self.d.second_arg),
            ) {
                self.property_status_4();
            }
        }
    }

    /// SetVisible1
    fn set_visible1(&mut self, ff: u8) {
        self.d.status_of_properties = 2;
        if ff != b'K' {
            panic!("RunTimeError 2999");
        }
        let vis = self.last_ext(NotationKind::Functor).visible.clone();
        if vis.len() == 1 {
            self.d.status_of_properties = 3;
            self.d.visible1 = vis[0];
            self.d.visible2 = 0;
            if vis[0] == 0 {
                return;
            }
            self.d.first_arg = self.d.locus_as_const[vis[0] as usize];
            self.d.second_arg = 0;
            self.property_status_4();
        }
    }

    /// TheFormula of ProcessProperties
    fn the_formula(&mut self, bound_inc: i32, it: i32, b1: i32, b2: i32) -> Frm {
        let mut f = match self.d.definiens.as_ref() {
            None => {
                if self.d.redef {
                    // the last predicate pattern, also for functors
                    let nk = NotationKind::Predicate;
                    let n = self.last_ext(nk).prim_types.len() as i32;
                    let patt = (self.k.notat[nk.index()].len() + self.k.notat_ext[nk.index()].len())
                        as i32;
                    new_pred_frm(IK_FRM_PRED, self.d.which_one, self.loci_list(n), patt)
                } else {
                    new_incor_frm()
                }
            }
            Some(def) => {
                assert!(def.otherwise.is_some(), "MizAssert 2601");
                let tabs = &self.k.tabs;
                let mut f = new_verum();
                let mut oth = new_verum();
                for p in &def.partial_definientia {
                    oth = new_conj(oth, new_neg_dis(cp_frm(&p.guard)));
                    let ll = match def.def_sort {
                        b'm' => cp_frm(part_frm(&p.part_definiens)),
                        b'e' => new_eq_frm(tabs, new_it_trm(), part_trm(&p.part_definiens).clone()),
                        _ => panic!("RunTimeError 2511"),
                    };
                    f = new_conj(f, new_impl(cp_frm(&p.guard), ll));
                }
                let o = def.otherwise.as_ref().unwrap();
                let ll = match def.def_sort {
                    b'm' => cp_frm(part_frm(o)),
                    b'e' => new_eq_frm(tabs, new_it_trm(), part_trm(o).clone()),
                    _ => panic!("RunTimeError 2512"),
                };
                new_conj(f, new_impl(oth, ll))
            }
        };
        self.d.bound_inc = bound_inc;
        self.d.bound_for_first = b1;
        self.d.bound_for_second = b2;
        self.d.bound_for_it = it;
        self.frm_loci_in_property(&mut f);
        f
    }

    /// NewUnivI over FixedVar[v]
    fn univ_fixed(&self, v: i32, f: Frm) -> Frm {
        new_univ_i(
            self.rep.fixed_var_ident[v as usize],
            self.fixed_typ(v).clone(),
            f,
        )
    }

    fn reflexivity(&mut self, neg: bool) -> Frm {
        let mut f = self.the_formula(1, 1, 1, 1);
        if neg {
            f = new_neg_dis(f);
        }
        self.univ_fixed(self.d.first_arg, f)
    }

    /// Symmetry (neg1, neg2: false, false), Asymmetry (false, true),
    /// Connectedness (true, false) and their antonymic forms
    fn symmetry_like(&mut self, neg1: bool, neg2: bool) -> Frm {
        let mut f1 = self.the_formula(2, 1, 1, 2);
        let mut f2 = self.the_formula(2, 1, 2, 1);
        if neg1 {
            f1 = new_neg_dis(f1);
        }
        if neg2 {
            f2 = new_neg_dis(f2);
        }
        let f = self.univ_fixed(self.d.second_arg, new_impl(f1, f2));
        self.univ_fixed(self.d.first_arg, f)
    }

    /// SwapLociInType
    fn swap_loci(&self, t: &mut Trm) {
        if t.sort == IK_TRM_CONSTANT {
            let nr = t.var_nr();
            if nr == self.d.first_arg {
                *t.var_nr_mut() = self.d.second_arg;
            } else if nr == self.d.second_arg {
                *t.var_nr_mut() = self.d.first_arg;
            }
        }
    }

    fn commutativity(&mut self) -> Frm {
        let len = self.last_ext(NotationKind::Functor).prim_types.len() as i32;
        let mut t = self.it_typ().clone();
        within_typ(&mut t, &mut |x| self.swap_loci(x));
        if !eq_typ(&self.k.tabs, self.it_typ(), &t) {
            let pos = self.d.prop_pos;
            self.k.error(pos, 84);
        }
        if self.d.definiens.is_none() {
            if !self.d.redef {
                return new_incor_frm();
            }
            self.d.bound_inc = 2;
            self.d.bound_for_first = 1;
            self.d.bound_for_second = 2;
            let mut t1 = new_func_trm(self.d.which_one, self.loci_list(len));
            within_trm(&mut t1, &mut |x| self.loci_in_property(x));
            self.d.bound_for_first = 2;
            self.d.bound_for_second = 1;
            let mut t2 = new_func_trm(self.d.which_one, self.loci_list(len));
            within_trm(&mut t2, &mut |x| self.loci_in_property(x));
            let f = new_eq_frm(&self.k.tabs, t1, t2);
            let f = self.univ_fixed(self.d.second_arg, f);
            return self.univ_fixed(self.d.first_arg, f);
        }
        let f1 = self.the_formula(3, 1, 2, 3);
        let f2 = self.the_formula(3, 1, 3, 2);
        let f = self.univ_fixed(self.d.second_arg, new_impl(f1, f2));
        let f = self.univ_fixed(self.d.first_arg, f);
        new_univ(self.it_typ().clone(), f)
    }

    /// The first visible argument of the functor pattern as a constant
    fn first_visible_const(&mut self) -> i32 {
        let v = self.last_ext(NotationKind::Functor).visible[0];
        self.d.locus_as_const[v as usize]
    }

    fn idempotence(&mut self) -> Frm {
        let fa = self.first_visible_const();
        let pos = self.d.prop_pos;
        if !self.k.tabs.is_wider_than(
            self.it_typ(),
            self.fixed_typ(fa).clone(),
            self.k.bound_var_nbr,
        ) {
            self.k.error(pos, 78);
            return new_incor_frm();
        }
        if self.d.redef {
            self.k.error(pos, 89);
            return new_incor_frm();
        }
        if self.d.definiens.is_none() {
            return new_incor_frm();
        }
        let f = self.the_formula(1, 1, 1, 1);
        new_univ_i(
            self.rep.fixed_var_ident[self.d.first_arg as usize],
            self.fixed_typ(fa).clone(),
            f,
        )
    }

    fn involutiveness(&mut self) -> Frm {
        let fa = self.first_visible_const();
        let pos = self.d.prop_pos;
        if !eq_typ(&self.k.tabs, self.it_typ(), self.fixed_typ(fa)) {
            self.k.error(pos, 85);
            return new_incor_frm();
        }
        if self.d.redef {
            self.k.error(pos, 89);
            return new_incor_frm();
        }
        if self.d.definiens.is_none() {
            return new_incor_frm();
        }
        let f1 = self.the_formula(2, 1, 2, 0);
        let f2 = self.the_formula(2, 2, 1, 0);
        let it = self.it_typ().clone();
        new_univ(it.clone(), new_univ(it, new_impl(f1, f2)))
    }

    fn projectivity(&mut self) -> Frm {
        let fa = self.first_visible_const();
        let pos = self.d.prop_pos;
        let mut l = Some(self.it_typ().clone());
        if l.as_ref().unwrap().sort != IK_ERROR {
            let src = l.take().unwrap();
            l = self
                .k
                .tabs
                .widening_of(self.fixed_typ(fa), src, self.k.bound_var_nbr);
        }
        let ok = match &l {
            None => false,
            Some(t) => {
                let ft = self.fixed_typ(fa);
                t.sort != IK_ERROR
                    && self.k.tabs.eq_radices(t, ft)
                    && ft
                        .lower
                        .is_subset_of(&t.upper, |a, b| eq_attr(&self.k.tabs, a, b))
            }
        };
        if !ok {
            self.k.error(pos, 85);
            return new_incor_frm();
        }
        if self.d.redef {
            self.k.error(pos, 89);
            return new_incor_frm();
        }
        if self.d.definiens.is_none() {
            return new_incor_frm();
        }
        let f1 = self.the_formula(2, 1, 2, 0);
        let f2 = self.the_formula(2, 1, 1, 0);
        let it = self.it_typ().clone();
        new_univ(it, new_univ(self.fixed_typ(fa).clone(), new_impl(f1, f2)))
    }

    /// The set of the elements: ex X being set st for x being ItTyp st
    /// `f` holds x in X
    fn sethood_exis(&self, f: Frm) -> Frm {
        let set = new_standard_typ(
            IK_TYP_MODE,
            AttrCollection::new(),
            AttrCollection::new(),
            self.k.tabs.rq(RQ_SET_MODE),
            Vec::new(),
        );
        let belongs = new_pred_frm(
            IK_FRM_PRED,
            self.k.tabs.rq(RQ_BELONGS_TO),
            vec![new_var_trm(IK_TRM_BOUND, 2), new_var_trm(IK_TRM_BOUND, 1)],
            0,
        );
        new_exis(set, new_univ(self.it_typ().clone(), new_impl(f, belongs)))
    }

    fn sethood(&mut self) -> Frm {
        let Some(def) = self.d.definiens.clone() else {
            return new_incor_frm();
        };
        self.d.bound_inc = 2;
        self.d.bound_for_first = 0;
        self.d.bound_for_second = 0;
        self.d.bound_for_it = 2;
        if def.partial_definientia.is_empty() {
            let o = def
                .otherwise
                .as_ref()
                .unwrap_or_else(|| panic!("MizAssert 2591"));
            let mut f = cp_frm(part_frm(o));
            within_frm(&mut f, &mut |t| self.loci_in_property_sethood(t));
            return self.sethood_exis(f);
        }
        assert!(def.otherwise.is_some(), "MizAssert 2592");
        let mut res: Option<Frm> = None;
        let mut oth = new_verum();
        for p in &def.partial_definientia {
            oth = new_conj(oth, new_neg_dis(cp_frm(&p.guard)));
            let mut ll = cp_frm(part_frm(&p.part_definiens));
            self.frm_loci_in_property(&mut ll);
            let ll = new_conj(cp_frm(&p.guard), self.sethood_exis(ll));
            res = Some(match res {
                None => ll,
                Some(f) => new_disj(f, ll),
            });
        }
        let mut ll = cp_frm(part_frm(def.otherwise.as_ref().unwrap()));
        self.frm_loci_in_property(&mut ll);
        let ll = self.sethood_exis(ll);
        new_disj(res.unwrap(), new_conj(oth, ll))
    }

    /// ProcessProperties
    fn process_properties(&mut self, ff: u8) {
        while self.k.cur_kind() == IK_PROPERTY {
            let nr = self.k.cur_nr();
            self.rep.o.el_start0(EL_JUSTIFIED_PROPERTY);
            self.rep
                .o
                .el1(prop_2_xml_elem(ALL_PROPERTY_KINDS[nr as usize]));
            self.d.status_of_properties = 0;
            match ff {
                b'R' | b'K' => {
                    if (1..=9).contains(&nr) {
                        self.set_visible2(ff);
                    } else if nr == 10 || nr == 11 {
                        self.set_visible1(ff);
                    } else if nr == 12 {
                        self.d.status_of_properties = 1;
                    }
                }
                b'M' if nr == 12 => {
                    self.d.visible1 = 0;
                    self.d.visible2 = 0;
                    self.d.first_arg = 0;
                    self.d.second_arg = 0;
                    self.d.status_of_properties = if self.d.redef { 5 } else { 1 };
                }
                _ => {}
            }
            self.d.properties_occ = true;
            let cond = match self.d.status_of_properties {
                0 => {
                    self.k.in_pos();
                    new_incor_frm()
                }
                1 => {
                    self.d.prop_pos = self.k.in_pos();
                    let ra = self.d.redef_antonym;
                    match nr {
                        0 => new_incor_frm(),
                        1 => {
                            self.pred_property(1);
                            if ra {
                                self.symmetry_like(true, true)
                            } else {
                                self.symmetry_like(false, false)
                            }
                        }
                        2 => {
                            self.pred_property(2);
                            self.reflexivity(ra)
                        }
                        3 => {
                            self.pred_property(3);
                            self.reflexivity(!ra)
                        }
                        4 => {
                            self.func_property(4);
                            self.k.err_imm(77);
                            new_incor_frm()
                        }
                        5 => {
                            self.pred_property(5);
                            self.k.err_imm(77);
                            new_incor_frm()
                        }
                        6 => {
                            self.func_property(6);
                            self.commutativity()
                        }
                        7 => {
                            self.pred_property(7);
                            self.symmetry_like(!ra, ra)
                        }
                        8 => {
                            self.pred_property(8);
                            self.symmetry_like(ra, !ra)
                        }
                        9 => {
                            self.func_property(9);
                            self.idempotence()
                        }
                        10 => {
                            self.func_property(10);
                            self.involutiveness()
                        }
                        11 => {
                            self.func_property(11);
                            self.projectivity()
                        }
                        12 => {
                            self.mode_property(12);
                            self.sethood()
                        }
                        _ => panic!("RunTimeError 2013"),
                    }
                }
                s => {
                    self.k.in_pos();
                    match s {
                        2 => match nr {
                            1 | 2 | 3 | 5 | 7 | 8 => self.k.err_imm(81),
                            6 | 9 => self.k.err_imm(82),
                            10 | 11 => self.k.err_imm(83),
                            _ => panic!("RunTimeError 2999"),
                        },
                        3 => self.k.err_imm(79),
                        4 => self.k.err_imm(80),
                        5 => self.k.err_imm(77),
                        _ => {}
                    }
                    new_incor_frm()
                }
            };
            self.justify(0, 0, &cond);
            self.rep.o.el_end(EL_JUSTIFIED_PROPERTY);
        }
    }
}

// ---------------------------------------------------------------------
// Definientia and definitional theorems

impl Analyzer {
    /// Parametrization
    fn parametrization(&mut self) {
        self.fixed_base = self.k.g.var_nbr;
        self.k.in_pos();
        self.rep.o.el_start(EL_LET);
        self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
        self.rep.o.attr_end();
        self.k.in_word();
        while self.k.cur_kind() == b'Q' {
            let nbr = self.k.g.var_nbr;
            let n = self.k.cur_nr();
            self.k.g.var_nbr += n;
            if self.k.g.var_nbr - self.k.def_base > self.max_arg_nbr as i32 {
                panic!("OverflowError 937");
            }
            for i in 1..=n {
                self.k.in_word();
                self.rep.fixed_var_ident[(nbr + i) as usize] = self.k.cur_nr();
            }
            self.k.fraenkel_term_allowed = false;
            let typ = self.read_type();
            self.k.fraenkel_term_allowed = true;
            for i in nbr + 1..=self.k.g.var_nbr {
                let fv = &mut self.k.fixed_var[i as usize];
                fv.typ = Some(if typ.sort != IK_ERROR {
                    typ.clone()
                } else {
                    new_incor_typ()
                });
                fv.exp = false;
            }
            self.k.in_word();
        }
        self.write_qualified();
        let fb = self.fixed_base;
        self.param_decl(fb);
        self.rep.o.el_end(EL_LET);
    }

    /// Meaning (and MeaningEq for a term definiendum)
    fn meaning(&self, def: Def, definiendum: DefPart) -> Frm {
        let tabs = &self.k.tabs;
        let eq = matches!(definiendum, DefPart::Trm(_));
        if eq {
            assert!(def.def_sort == b'e', "MizAssert 2598");
        } else {
            assert!(def.def_sort == b'm', "MizAssert 2597");
        }
        let body = |p: &DefPart| match &definiendum {
            DefPart::Frm(d) => new_bicond(cp_frm(d), part_frm(p).clone()),
            DefPart::Trm(d) => new_eq_frm(tabs, d.clone(), part_trm(p).clone()),
        };
        let mut f = new_verum();
        let mut f2 = new_verum();
        for p in &def.partial_definientia {
            if def.otherwise.is_some() {
                f2 = new_conj(f2, new_neg_dis(cp_frm(&p.guard)));
            }
            f = new_conj(f, new_impl(cp_frm(&p.guard), body(&p.part_definiens)));
        }
        if let Some(o) = &def.otherwise {
            f = new_conj(f, new_impl(f2, body(o)));
        }
        within_frm(&mut f, &mut |t| self.change_decl_const_to_bound(t));
        f
    }

    /// CC_FormalArgs
    fn cc_formal_args(&self) -> TrmList {
        (self.k.g.dem_base + 1..=self.k.g.var_nbr)
            .filter(|&k| self.k.fixed_var[k as usize].skel_const_nr != 0)
            .map(|k| new_var_trm(IK_TRM_CONSTANT, k))
            .collect()
    }

    /// BB_FormalArgs
    fn bb_formal_args(&self) -> TrmList {
        let mut l = self.cc_formal_args();
        for t in l.iter_mut() {
            within_trm(t, &mut |x| self.change_decl_const_to_bound(x));
        }
        l
    }

    /// ChangeDeclConstToLoci
    fn decl_const_to_loci(&self, t: &mut Trm) {
        match t.sort {
            IK_TRM_CONSTANT => {
                let nr = t.var_nr();
                let sk = self.k.fixed_var[nr as usize].skel_const_nr;
                if nr > self.k.g.dem_base && sk != 0 {
                    t.sort = IK_TRM_LOCUS;
                    *t.var_nr_mut() = sk;
                }
            }
            IK_TRM_IT => *t = new_var_trm(IK_TRM_LOCUS, self.k.g.gen_count),
            _ => {}
        }
    }

    fn part_to_loci(&self, p: &DefPart) -> DefPart {
        match p {
            DefPart::Frm(f) => {
                let mut f = cp_frm(f);
                within_frm(&mut f, &mut |t| self.decl_const_to_loci(t));
                DefPart::Frm(f)
            }
            DefPart::Trm(t) => {
                let mut t = t.clone();
                within_trm(&mut t, &mut |x| self.decl_const_to_loci(x));
                DefPart::Trm(t)
            }
        }
    }

    /// CreateDefinientia
    fn create_definientia(&mut self) {
        let base = self.k.definientia.len();
        let list = std::mem::take(&mut self.d.definition_list);
        for item in &list {
            if item.ddef.is_none() && item.constr_kind == b':' {
                self.d.def_th_nr += 1;
            }
            let Some(ddef) = &item.ddef else { continue };
            self.k.g.gen_count = item.sk_it;
            self.d.def_th_nr += 1;
            let kind = item.constr_kind;
            let mut nr = item.constr_nr;
            match kind {
                b'M' | b'R' | b'V' | b'K' => {
                    let w = self.k.tabs.at(constructor_kind(kind), nr).which_constr_nr;
                    if w != 0 {
                        nr = w;
                    }
                }
                b':' => continue,
                _ => {}
            }
            let mut a = new_verum();
            for e in self.prefix_entries(item.prefix_len) {
                if e.form == b'A' {
                    let RsnBody::Snt { d_snt, .. } = &e.body else {
                        panic!("an assumption entry without a sentence")
                    };
                    a = new_conj(cp_frm(d_snt), a);
                }
            }
            within_frm(&mut a, &mut |t| self.decl_const_to_loci(t));
            let mut partial = Vec::new();
            for p in &ddef.partial_definientia {
                let pd = match (ddef.def_sort, &p.part_definiens) {
                    (b'm', DefPart::Frm(_)) | (b'e', DefPart::Trm(_)) => {
                        self.part_to_loci(&p.part_definiens)
                    }
                    _ => panic!("RunTimeError 2515"),
                };
                let mut g = cp_frm(&p.guard);
                within_frm(&mut g, &mut |t| self.decl_const_to_loci(t));
                partial.push(PartDef {
                    part_definiens: pd,
                    guard: g,
                });
            }
            let otherwise = ddef.otherwise.as_ref().map(|o| match (ddef.def_sort, o) {
                (b'm', DefPart::Frm(_)) | (b'e', DefPart::Trm(_)) => self.part_to_loci(o),
                _ => panic!("RunTimeError 2516"),
            });
            let d = Definiens {
                constr_kind: kind,
                constr_nr: nr,
                def_nr: self.d.def_th_nr,
                article: self.d.article_id.clone(),
                primary_list: item.primary_list.clone(),
                lab_id: item.sk_lab_id,
                essentials: item.essentials.clone(),
                assumptions: Some(a),
                definiens: Def {
                    def_sort: ddef.def_sort,
                    partial_definientia: partial,
                    otherwise,
                },
            };
            self.k.definientia.push(d);
        }
        self.d.definition_list = list;
        for z in base..self.k.definientia.len() {
            self.rep.out_definiens(&self.k.definientia[z], z as i32 + 1);
        }
    }

    /// DefinitionalTheorems
    fn definitional_theorems(&mut self) {
        let list = std::mem::take(&mut self.d.definition_list);
        for item in list {
            self.k.g.var_nbr = item.sk_var_nbr;
            let mut f = None;
            if let Some(def) = item.ddef {
                self.k.g.gen_count = item.sk_it;
                let nr = item.constr_nr;
                let bvn = self.k.bound_var_nbr;
                let mut fr = match item.constr_kind {
                    b'R' => self.meaning(
                        def,
                        DefPart::Frm(new_pred_frm(IK_FRM_PRED, nr, self.cc_formal_args(), 0)),
                    ),
                    b'V' => {
                        if nr == 0 {
                            new_incor_frm()
                        } else {
                            let f1 = new_pred_frm(IK_FRM_ATTR, nr, self.cc_formal_args(), 0);
                            let (anr, a) = self.k.tabs.adjust_attr_frm_owned(&f1);
                            self.meaning(def, DefPart::Frm(new_pred_frm(IK_FRM_ATTR, anr, a, 0)))
                        }
                    }
                    b'K' => {
                        let sample = new_func_trm(nr, self.cc_formal_args());
                        if item.means_occurs == b'e' {
                            self.k.g.gen_count -= 1;
                            let f = self.meaning(def, DefPart::Trm(sample));
                            self.k.g.gen_count += 1;
                            f
                        } else {
                            let args = self.bb_formal_args();
                            let ct = self.k.tabs.at(ConstructorsKind::Functor, nr).typ().clone();
                            let t = self.k.inst_typ_k(&ct, &args);
                            let eq = new_eq_frm(&self.k.tabs, new_it_trm(), sample);
                            new_univ(t, self.meaning(def, DefPart::Frm(eq)))
                        }
                    }
                    b'M' => {
                        let ct = self.k.tabs.at(ConstructorsKind::Mode, nr).typ().clone();
                        let cc = self.cc_formal_args();
                        let new_type = new_standard_typ(
                            IK_TYP_MODE,
                            AttrCollection::new(),
                            inst_cluster(&ct.upper, &cc, bvn),
                            nr,
                            self.cc_formal_args(),
                        );
                        let args = self.bb_formal_args();
                        let t = self.k.inst_typ_k(&ct, &args);
                        new_univ(
                            t,
                            self.meaning(def, DefPart::Frm(new_qual_frm(new_it_trm(), new_type))),
                        )
                    }
                    k => panic!("ProcessDefinition of kind {k}"),
                };
                for e in self.prefix_entries(item.prefix_len) {
                    fr = match (&e.form, &e.body) {
                        (
                            b'D',
                            RsnBody::List {
                                sk_list, sk_idents, ..
                            },
                        ) => new_univ_list(sk_list, sk_idents, fr),
                        (b'A', RsnBody::Snt { sk_snt, .. }) => new_impl(cp_frm(sk_snt), fr),
                        _ => panic!("RunTimeError 2010"),
                    };
                }
                f = Some((item.sk_id, item.sk_lab_id, fr));
            } else if item.constr_kind == b':' {
                f = Some((0, 0, new_verum()));
            }
            if let Some((id, lab_id, fr)) = f {
                self.rep.o.el_start(EL_DEF_THEOREM);
                let k = item.constr_kind;
                if matches!(k, b'K' | b'M' | b'R' | b'V') {
                    self.rep.o.attr(AT_CONSTR_KIND, &[k]);
                    self.rep.o.int_attr(AT_CONSTR_NR, item.constr_nr);
                }
                self.rep.o.attr_end();
                let pos = self.k.cur_pos;
                self.rep.out_propos(id, lab_id, pos, &fr);
                self.rep.o.el_end(EL_DEF_THEOREM);
            }
        }
    }

    /// The patterns of the item (Do_Patterns): those added since
    /// `start` (the extension counts at the item's start)
    fn do_patterns(&mut self, start: &[usize; 8]) {
        for nk in ALL_NOTATION_KINDS {
            let i = nk.index();
            let base = self.k.notat[i].len();
            for k in start[i]..self.k.notat_ext[i].len() {
                self.rep
                    .out_pattern(&self.k.notat_ext[i][k], (base + k + 1) as i32);
            }
        }
    }

    fn ext_counts(&self) -> [usize; 8] {
        std::array::from_fn(|i| self.k.notat_ext[i].len())
    }

    /// The start of a definitional item (`kind`, the redefinition and
    /// expandable attributes are written by the caller)
    fn definition_item_start(&mut self, kind: u8) {
        self.rep.o.el_start(EL_DEFINITION);
        self.rep.o.attr(AT_KIND, &[kind]);
    }

    /// Definition
    pub(super) fn definition(&mut self) {
        let pos = self.k.in_pos();
        self.d.definiendum_args = Vec::new();
        let saved = self.save_level();
        self.open_def();
        self.rep.o.el_start(EL_DEFINITION_BLOCK);
        self.rep.out_pos_as_attrs(pos);
        self.rep.o.attr_end();
        self.k.mark_terms_in_tt_coll();
        let saved_entry = self.k.g.last_entry.take();
        self.k.g.gen_count = 0;
        self.k.g.dem_base = self.k.g.var_nbr;
        self.d.definition_list = Vec::new();
        while self.k.cur_kind() != IK_MSC_END_BLOCK {
            self.d.redef = false;
            for c in self.d.corr_cond.iter_mut().skip(1) {
                *c = None;
            }
            self.k.it_typ = None;
            let start = self.ext_counts();
            self.d.which_one = 0;
            self.d.superfluous = 0;
            self.d.properties_occ = false;
            self.d.def_node.means_occurs = b' ';
            let kind = self.k.cur_kind();
            match kind {
                IK_ITM_GENERALIZATION => {
                    let decl_base = self.k.g.var_nbr;
                    self.exportable(|a| a.parametrization());
                    self.skel_list(b'D', decl_base);
                }
                IK_ITM_ASSUMPTION => {
                    self.d.non_permissive = false;
                    self.k.in_pos();
                    self.rep.o.el_start0(EL_ASSUME);
                    self.k.in_word();
                    let c = self.exportable(|a| a.read_propositions());
                    self.out_propositions(&c);
                    self.rep.o.el_end(EL_ASSUME);
                    self.k.in_word();
                    let f = Self::conjugate_propositions(&c);
                    self.skel_snt(b'A', f);
                }
                IK_ITM_EX_ASSUMPTION => {
                    self.d.non_permissive = false;
                    let var_base = self.k.g.var_nbr;
                    self.k.in_pos();
                    self.rep.o.el_start(EL_GIVEN);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    let c = self.exportable(|a| {
                        a.get_qualified_list(-1);
                        a.read_propositions()
                    });
                    self.k.in_word();
                    let f = Self::conjugate_propositions(&c);
                    let f = self.x_formula(f);
                    let pos = self.k.cur_pos;
                    self.rep.out_propos(0, 0, pos, &f);
                    self.skel_snt(b'A', f);
                    self.write_qualified();
                    self.out_propositions(&c);
                    self.rep.o.el_end(EL_GIVEN);
                    for i in var_base + 1..=self.k.g.var_nbr {
                        self.k.fixed_var[i as usize].skel_const_nr = 0;
                    }
                }
                IK_ITM_DEF_MODE | IK_ITM_REDEF_MODE => {
                    let redef = kind == IK_ITM_REDEF_MODE;
                    self.definition_item_start(b'M');
                    if redef {
                        self.rep.o.attr(AT_REDEFINITION, b"true");
                    }
                    self.exportable(|a| {
                        if redef {
                            a.redef_mode_pattern()
                        } else {
                            a.def_mode_pattern()
                        }
                    });
                    self.write_definiens_label();
                    self.rep.o.attr_end();
                    self.correctness();
                    self.process_properties(b'M');
                    if !redef || self.d.superfluous != 0 || self.d.specified {
                        self.insert_mode();
                    }
                    self.def_mode_tail();
                    self.write_definiens();
                    self.do_patterns(&start);
                    self.rep.o.el_end(EL_DEFINITION);
                }
                IK_ITM_DEF_EXPAND_MODE => {
                    self.definition_item_start(b'M');
                    self.rep.o.attr(AT_EXPANDABLE, b"true");
                    self.exportable(|a| a.def_expandable_mode());
                    self.write_definiens_label();
                    self.rep.o.attr_end();
                    self.correctness();
                    self.process_properties(b'M');
                    self.do_patterns(&start);
                    self.rep.o.el_end(EL_DEFINITION);
                }
                IK_ITM_DEF_PR_ATTR | IK_ITM_REDEF_PR_ATTR => {
                    let redef = kind == IK_ITM_REDEF_PR_ATTR;
                    self.definition_item_start(b'V');
                    if redef {
                        self.rep.o.attr(AT_REDEFINITION, b"true");
                    }
                    self.exportable(|a| {
                        if redef {
                            a.redef_pred_attribute_pattern()
                        } else {
                            a.def_pred_attribute_pattern()
                        }
                    });
                    self.write_definiens_label();
                    self.rep.o.attr_end();
                    self.correctness();
                    self.process_properties(b'V');
                    if !redef || self.d.superfluous != 0 {
                        self.insert_pred_attribute();
                    }
                    self.def_attr_tail();
                    self.write_definiens();
                    self.do_patterns(&start);
                    self.rep.o.el_end(EL_DEFINITION);
                }
                IK_ITM_DEF_PRED | IK_ITM_REDEF_PRED => {
                    let redef = kind == IK_ITM_REDEF_PRED;
                    self.definition_item_start(b'R');
                    if redef {
                        self.rep.o.attr(AT_REDEFINITION, b"true");
                    }
                    self.exportable(|a| {
                        if redef {
                            a.redef_pred_pattern()
                        } else {
                            a.def_pred_pattern()
                        }
                    });
                    self.write_definiens_label();
                    self.rep.o.attr_end();
                    self.correctness();
                    self.process_properties(b'R');
                    if !redef || self.d.superfluous != 0 || self.d.properties_occ {
                        self.insert_predicate();
                    }
                    self.def_pred_tail();
                    self.write_definiens();
                    self.do_patterns(&start);
                    self.rep.o.el_end(EL_DEFINITION);
                }
                IK_ITM_DEF_FUNC | IK_ITM_REDEF_FUNC => {
                    let redef = kind == IK_ITM_REDEF_FUNC;
                    self.definition_item_start(b'K');
                    if redef {
                        self.rep.o.attr(AT_REDEFINITION, b"true");
                    }
                    self.exportable(|a| {
                        if redef {
                            a.redef_func_pattern()
                        } else {
                            a.def_func_pattern()
                        }
                    });
                    self.write_definiens_label();
                    self.rep.o.attr_end();
                    self.correctness();
                    self.process_properties(b'K');
                    if !redef
                        || self.d.superfluous != 0
                        || self.d.specified
                        || self.d.properties_occ
                    {
                        self.insert_functor();
                    }
                    self.def_func_tail();
                    self.write_definiens();
                    self.do_patterns(&start);
                    self.rep.o.el_end(EL_DEFINITION);
                }
                IK_ITM_DEF_STRUCT => {
                    self.definition_item_start(b'G');
                    self.rep.o.attr_end();
                    self.exportable(|a| a.def_struct());
                    self.correctness();
                    self.process_properties(b'G');
                    self.do_patterns(&start);
                    self.rep.o.el_end(EL_DEFINITION);
                }
                IK_ITM_CANCELED => {
                    self.k.in_word();
                    match self.k.cur_kind() {
                        IK_DEF_THEOREM_CANCELED => {
                            self.d.def_node.kind = b':';
                            let n = self.new_def_node(b' ', b':', 0, 0, None, 0);
                            self.d.definition_list.push(n);
                        }
                        IK_THEOREM_CANCELED => self.k.err_imm(278),
                        IK_SCHEME_CANCELED => self.k.err_imm(279),
                        _ => {}
                    }
                    self.k.in_word();
                }
                _ => self.statement(),
            }
            self.display_line();
        }
        let pos = self.k.in_pos();
        self.k.in_word();
        self.rep.out_end_pos(pos);
        self.rep.o.el_end(EL_DEFINITION_BLOCK);
        self.create_definientia();
        let var_nbr = self.k.g.var_nbr;
        self.definitional_theorems();
        self.k.g.var_nbr = var_nbr;
        self.d.definiendum_args = Vec::new();
        self.close_def();
        self.dispose_level(saved, saved_entry);
    }

    /// gExportableItem:=true; gConstInExportableItemOcc:=false around `f`
    fn exportable<T>(&mut self, f: impl FnOnce(&mut Analyzer) -> T) -> T {
        self.k.exportable_item = true;
        self.k.const_in_exportable_item_occ = false;
        let r = f(self);
        self.k.exportable_item = false;
        self.k.const_in_exportable_item_occ = false;
        r
    }
}

// ---------------------------------------------------------------------
// Registrations

impl Analyzer {
    /// AnalyzeCluster: the attributes analyzed (with the error, those
    /// before it)
    fn analyze_cluster(&mut self, list: &[AttrNode], typ: &Typ) -> Vec<Attr> {
        let mut attrs = Vec::new();
        for item in list.iter().rev() {
            let Some(mut a) = self.k.analyze_attribute(item, typ) else {
                if typ.sort != IK_ERROR && item.nr != 0 {
                    self.k.error(item.pos, 115);
                }
                return attrs;
            };
            if !item.neg {
                a.neg = if a.neg == 0 { 1 } else { 0 };
            }
            if !typ.lower.consistent {
                self.k.error(item.pos, 95);
                return attrs;
            }
            attrs.insert(0, a);
        }
        attrs
    }

    /// AddToCluster
    fn add_to_cluster(&mut self, attrs: Vec<Attr>, c: &mut AttrCollection) {
        for a in attrs {
            c.insert(&self.k.tabs, a);
        }
        if !c.consistent {
            self.k.err_imm(95);
        }
    }

    /// The attributive formula `B1 is list` (AttributiveFormula.Analyze)
    fn attr_frm_of_bound1(&mut self, list: &[AttrNode]) -> Frm {
        let pos = self.k.cur_pos;
        let e = Exp::AttrFrm {
            pos,
            subject: Box::new(Exp::Simple {
                sort: b'B',
                nr: 1,
                pos,
            }),
            attrs: list.to_vec(),
        };
        self.k.analyze_frm(&e)
    }

    /// DefExistentialCluster
    fn def_existential_cluster(&mut self) {
        let mut error_occ = false;
        self.k.in_pos();
        let list = self.k.load_ipn_coll();
        let typ = self.read_type();
        self.k.in_word();
        let ll_typ = self.k.tabs.adjusted_type(&typ);
        self.k.bound_var_nbr = 1;
        self.k.bound_var[1] = Some(typ.clone());
        let frm = self.attr_frm_of_bound1(&list);
        let mut clu = ll_typ.lower.clone();
        let attrs = self.analyze_cluster(&list, &typ);
        self.add_to_cluster(attrs, &mut clu);
        self.d.corr_cond[SY_EXISTENCE] = Some(new_neg_dis(new_univ(typ, new_neg_dis(frm))));
        let tl = self.create_loci_list(1, self.d.d_prim_length);
        self.init_access();
        self.init_loci_for_cluster(&clu);
        if !self.all_loci_accessible_in_typ(&tl, &ll_typ) {
            self.k.bound_var_nbr = 0;
            error_occ = true;
            self.k.err_imm(100);
        }
        if ll_typ.sort == IK_ERROR || self.k.const_in_exportable_item_occ {
            error_occ = true;
        }
        if !error_occ {
            let abs = 1
                + (self.k.registered_cluster.len() + self.k.registered_cluster_ext.len()) as i32
                - self.d.reg_cluster_base;
            let art = self.d.article_id.clone();
            let c = self.k.register_rcluster(abs, &art, &clu, tl, &ll_typ);
            self.rep.out_rcluster(&c);
            self.k.registered_cluster_ext.push(c);
        } else {
            self.rep.out_err_cluster(EL_R_CLUSTER, &self.d.article_id);
        }
        self.k.bound_var_nbr = 0;
    }

    /// DefConditionalCluster
    fn def_conditional_cluster(&mut self) {
        let mut error_occ = false;
        self.k.in_pos();
        let list = self.k.load_ipn_coll();
        let list1 = self.k.load_ipn_coll();
        let typ = self.read_type();
        let mut ll_typ = self.k.tabs.adjusted_type(&typ);
        let mut clu = ll_typ.lower.clone();
        let a1 = self.analyze_cluster(&list, &typ);
        self.add_to_cluster(a1, &mut clu);
        let mut clu1 = ll_typ.lower.clone();
        let a2 = self.analyze_cluster(&list1, &typ);
        self.add_to_cluster(a2, &mut clu1);
        self.k.bound_var_nbr = 1;
        self.k.bound_var[1] = Some(typ.clone());
        let frm = self.attr_frm_of_bound1(&list);
        let frm1 = self.attr_frm_of_bound1(&list1);
        self.d.corr_cond[SY_COHERENCE] = Some(new_univ(typ, new_impl(frm, frm1)));
        ll_typ.lower = AttrCollection::new();
        ll_typ.upper = AttrCollection::new();
        let tl = self.create_loci_list(1, self.d.d_prim_length);
        self.init_access();
        self.init_loci_for_cluster(&clu);
        if !self.all_loci_accessible_in_typ(&tl, &ll_typ) {
            error_occ = true;
            self.k.err_imm(100);
        }
        if ll_typ.sort == IK_ERROR || self.k.const_in_exportable_item_occ {
            error_occ = true;
        }
        if !error_occ {
            let abs = 1
                + (self.k.conditional_cluster.items.len() + self.k.conditional_cluster_ext.len())
                    as i32
                - self.d.cond_cluster_base;
            let art = self.d.article_id.clone();
            let c = self.k.register_ccluster(abs, &art, clu, clu1, tl, &ll_typ);
            self.rep.out_ccluster(&c);
            self.k.conditional_cluster_ext.push(c);
        } else {
            self.rep.out_err_cluster(EL_C_CLUSTER, &self.d.article_id);
        }
        self.k.in_word();
        self.k.bound_var_nbr = 0;
    }

    /// DefFunctorCluster
    fn def_functor_cluster(&mut self) {
        let mut error_occ = false;
        self.k.in_pos();
        self.k.bound_var_nbr = 0;
        let e = self.k.load_term();
        let mut trm = self.k.analyze_trm(&e);
        if !matches!(
            trm.sort,
            IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG | IK_ERROR
        ) {
            self.k.err_imm(96);
            error_occ = true;
            trm = new_incor_trm();
        }
        let ll_trm = if trm.sort == IK_TRM_FUNCTOR {
            let (nr, args) = self.k.tabs.adjust_trm(&trm);
            new_func_trm(nr, args.to_vec())
        } else {
            trm.clone()
        };
        let list = self.k.load_ipn_coll();
        self.k.in_word();
        let mut ll_typ = None;
        let typ = if self.k.cur_kind() == b'.' {
            let t = self.read_type();
            let r = if t.sort == IK_ERROR {
                self.k.get_trm_type(&ll_trm)
            } else {
                ll_typ = Some(t.clone());
                t
            };
            self.k.in_word();
            r
        } else {
            self.k.get_trm_type(&ll_trm)
        };
        let mut clu = typ.lower.clone();
        let attrs = self.analyze_cluster(&list, &typ);
        let conj_of = |attrs: &[Attr], subject: &Trm| -> Vec<Frm> {
            attrs
                .iter()
                .map(|a| {
                    let f = new_pred_frm(
                        IK_FRM_ATTR,
                        a.nr,
                        add_to_trm_list(a.args.clone(), subject.clone()),
                        0,
                    );
                    if a.neg == 0 {
                        new_neg(f)
                    } else {
                        f
                    }
                })
                .collect()
        };
        if ll_typ.is_some() {
            self.k.bound_var_nbr = 1;
            self.k.bound_var[1] = Some(typ.clone());
            let f = new_eq_frm(&self.k.tabs, new_var_trm(IK_TRM_BOUND, 1), trm.clone());
            let c = conj_of(&attrs, &new_var_trm(IK_TRM_BOUND, 1));
            self.d.corr_cond[SY_COHERENCE] =
                Some(new_univ(typ.clone(), new_impl(f, new_conj_frm(c))));
            self.k.bound_var_nbr = 0;
        } else {
            let c = conj_of(&attrs, &trm);
            self.d.corr_cond[SY_COHERENCE] = Some(new_conj_frm(c));
        }
        self.add_to_cluster(attrs, &mut clu);
        let tl = self.create_loci_list(1, self.d.d_prim_length);
        self.init_access();
        if !self.all_loci_accessible_in_trm(&tl, &ll_trm) {
            error_occ = true;
            self.k.err_imm(100);
        }
        if ll_trm.sort == IK_ERROR || self.k.const_in_exportable_item_occ {
            error_occ = true;
        }
        if !error_occ {
            let abs = 1
                + (self.k.functor_cluster.items.len() + self.k.functor_cluster_ext.len()) as i32
                - self.d.func_cluster_base;
            let art = self.d.article_id.clone();
            let c = self
                .k
                .register_fcluster(abs, &art, &clu, tl, &ll_trm, ll_typ.as_ref());
            self.rep.out_fcluster(&c);
            self.k.functor_cluster_ext.push(std::rc::Rc::new(c));
        } else {
            self.rep.out_err_cluster(EL_F_CLUSTER, &self.d.article_id);
        }
    }

    /// RoundUpItem over the term collection (the pairs there at the
    /// start; the insertions shift the later ones)
    fn round_up_items(&mut self) {
        let n = self.k.term_collection.len();
        for z in 0..n {
            let pair = self.k.term_collection[z].clone();
            let clu = std::cell::RefCell::new(pair.typ.borrow().upper.clone());
            let mut clusters = Vec::new();
            if let Some((l, r)) = self
                .k
                .functor_cluster
                .find_interval(&self.k.tabs, &pair.trm)
            {
                for i in l..=r {
                    clusters.push(self.k.functor_cluster.at_index(i).clone());
                }
            }
            clusters.extend(self.k.functor_cluster_ext.iter().cloned());
            for fc in clusters {
                let typ = pair.typ.borrow().clone();
                self.k.round_up_with_fcluster(&fc, &pair.trm, &typ, &clu);
                if !clu.borrow().consistent {
                    break;
                }
            }
            pair.typ.borrow_mut().upper = clu.into_inner();
        }
    }

    /// FindPattern
    fn find_pattern(&mut self, kind: u8) -> IdentifyData {
        let mut err = false;
        let (form_nr, visible) = self.read_pattern();
        if form_nr == 0 || visible.contains(&0) {
            err = true;
        }
        self.k.in_word();
        let nk = notat_kind(kind);
        let mut constr_nr = 0;
        self.k.subst = empty_subst();
        let mut antonymic = false;
        // lPattNr is not initialized when no pattern is found (the
        // pattern is then not used)
        let mut patt_nr = 0;
        if form_nr != 0 {
            let mut found = false;
            if let Some(args) = Self::create_trm_list(&visible) {
                for k in (0..self.k.notat[nk.index()].len()).rev() {
                    let p = &self.k.notat[nk.index()][k];
                    if p.form_nr != form_nr {
                        continue;
                    }
                    let (pt, vis) = (p.prim_types.clone(), p.visible.clone());
                    if self.k.check_types(&pt, &vis, &args) {
                        let p = &self.k.notat[nk.index()][k];
                        constr_nr = p.rconstr_nr;
                        antonymic = p.antonymic;
                        patt_nr = k as i32;
                        found = true;
                        break;
                    }
                }
                if !found {
                    self.k.err_imm(113);
                }
            }
            if !found {
                err = true;
            }
        }
        let mut set = Vec::new();
        for &v in &visible {
            if v != 0 {
                set_insert(&mut set, v);
                let mut t = self.prim(v - self.k.def_base).clone();
                within_typ(&mut t, &mut |x| {
                    if x.sort == IK_TRM_LOCUS {
                        set_insert(&mut set, x.var_nr());
                    }
                });
            }
        }
        let tl = create_arg_list1(&self.k.subst);
        let pattern = match kind {
            IK_TRM_FUNCTOR => IdPattern::Trm(new_func_trm(constr_nr, tl)),
            _ => {
                let f = new_pred_frm(kind, constr_nr, tl, 1 + patt_nr);
                IdPattern::Frm(if antonymic { new_neg(f) } else { f })
            }
        };
        IdentifyData {
            err,
            pattern,
            args_set: set,
        }
    }

    /// DefReduction
    fn def_reduction(&mut self) {
        self.k.in_pos();
        self.k.bound_var_nbr = 0;
        let e1 = self.k.load_term();
        let e2 = self.k.load_term();
        let mut t1 = self.k.analyze_trm(&e1);
        let mut t2 = self.k.analyze_trm(&e2);
        let term_pos = self.k.cur_pos;
        let mut error_occ = false;
        if !self.k.reduction_allowed(&t1, &t2) {
            self.k.err_imm(257);
            error_occ = true;
            self.rep.o.el_start(EL_REDUCTION);
            self.rep.o.attr(AT_AID, &self.d.article_id);
            self.rep.o.int_attr(AT_NR, 0);
            self.rep.o.attr_end();
            self.rep.o.el1(EL_ERROR_REDUCTION);
            self.rep.o.el_end(EL_REDUCTION);
        }
        self.k.in_word();
        self.k.in_pos();
        self.d.corr_cond[SY_REDUCIBILITY] = Some(new_incor_frm());
        if error_occ {
            return;
        }
        let tl = self.create_loci_list(1, self.d.d_prim_length);
        self.init_access();
        if !self.all_loci_accessible_in_trm(&tl, &t1) {
            self.k.error(term_pos, 100);
        }
        self.d.corr_cond[SY_REDUCIBILITY] = Some(new_eq_frm(&self.k.tabs, t1.clone(), t2.clone()));
        self.k.trm_to_loci(&mut t1);
        self.k.trm_to_loci(&mut t2);
        let r = Reduction {
            abs_nr: 1 + self.d.reductions.len() as i32,
            article: self.d.article_id.clone(),
            primary_list: tl,
            terms: [t1, t2],
        };
        self.rep.out_reduction(&r);
        self.d.reductions.push(r);
    }

    /// DefIdentify
    fn def_identify(&mut self, kind: u8) {
        let mut err = false;
        self.k.in_pos();
        self.k.in_word();
        let l_id = self.find_pattern(kind);
        err |= l_id.err;
        let r_id = self.find_pattern(kind);
        err |= r_id.err;
        let mut all = l_id.args_set.clone();
        for &x in &r_id.args_set {
            set_insert(&mut all, x);
        }
        for _ in 0..(self.d.d_prim_length - all.len() as i32).max(0) {
            self.k.err_imm(100);
            err = true;
        }
        let mut common: Vec<i32> = l_id
            .args_set
            .iter()
            .copied()
            .filter(|x| set_has(&r_id.args_set, *x))
            .collect();
        let ld: Vec<i32> = l_id
            .args_set
            .iter()
            .copied()
            .filter(|x| !set_has(&r_id.args_set, *x))
            .collect();
        let rd: Vec<i32> = r_id
            .args_set
            .iter()
            .copied()
            .filter(|x| !set_has(&l_id.args_set, *x))
            .collect();
        let mut eq_args: Vec<(i32, i32)> = Vec::new();
        let bvn = self.k.bound_var_nbr;
        while self.k.cur_kind() != b';' {
            let l = self.k.cur_nr();
            self.k.in_pos();
            self.k.in_word();
            let r = self.k.cur_nr();
            self.k.in_pos();
            self.k.in_word();
            if l == 0 || r == 0 {
                err = true;
            }
            let (x, y, this, other) = if set_has(&ld, l) {
                (l, r, &ld, &rd)
            } else if set_has(&rd, l) {
                (r, l, &rd, &ld)
            } else {
                self.k.err_imm(99);
                err = true;
                continue;
            };
            rel_assign(&mut eq_args, x, y);
            if set_has(this, r) {
                self.k.err_imm(98);
                err = true;
            } else if !set_has(other, r) {
                self.k.err_imm(99);
                err = true;
            }
            // FixedVar[the right one] is wider than FixedVar[the left one]
            let (wide, narrow) = if set_has(&ld, l) { (r, l) } else { (l, r) };
            if !err
                && !self.k.tabs.is_wider_than(
                    self.fixed_typ(wide),
                    self.fixed_typ(narrow).clone(),
                    bvn,
                )
            {
                self.k.err_imm(139);
                err = true;
            }
        }
        self.k.in_word();
        for &(x, _) in &eq_args {
            set_insert(&mut common, x);
        }
        self.init_access();
        for &x in &common {
            self.d.loci_occ[x as usize] = true;
        }
        for k in 1..=self.d.d_prim_length {
            if self.d.loci_occ[k as usize] {
                let t = self.prim(k).clone();
                mark_loci_typ(&mut self.d.loci_occ, &t);
            }
        }
        let mut args = common.clone();
        for k in 1..=self.d.d_prim_length {
            if self.d.loci_occ[k as usize] {
                set_insert(&mut args, k);
            }
        }
        if args != l_id.args_set {
            self.k.err_imm(189);
            err = true;
        }
        let tabs = &self.k.tabs;
        let compat = |l: &IdPattern, r: &IdPattern| match (l, r) {
            (IdPattern::Trm(a), IdPattern::Trm(b)) => new_eq_frm(tabs, a.clone(), b.clone()),
            (IdPattern::Frm(a), IdPattern::Frm(b)) => new_bicond(a.clone(), b.clone()),
            _ => unreachable!(),
        };
        let cond = if err {
            new_incor_frm()
        } else if eq_args.is_empty() {
            compat(&l_id.pattern, &r_id.pattern)
        } else {
            let mut c: Vec<Frm> = eq_args
                .iter()
                .map(|&(x, y)| {
                    new_eq_frm(
                        tabs,
                        new_var_trm(IK_TRM_CONSTANT, x),
                        new_var_trm(IK_TRM_CONSTANT, y),
                    )
                })
                .collect();
            let f = if c.len() == 1 {
                c.pop().unwrap()
            } else {
                new_conj_frm(c)
            };
            new_impl(f, compat(&l_id.pattern, &r_id.pattern))
        };
        self.d.corr_cond[SY_COMPATIBILITY] = Some(cond);
        if !err {
            let tl = self.create_loci_list(1, self.d.d_prim_length);
            let to_loci = |a: &Analyzer, p: &IdPattern| match p {
                IdPattern::Trm(t) => {
                    let mut t = t.clone();
                    a.k.trm_to_loci(&mut t);
                    IdPattern::Trm(t)
                }
                IdPattern::Frm(f) => {
                    let mut f = cp_frm(f);
                    a.k.frm_to_loci(&mut f);
                    IdPattern::Frm(f)
                }
            };
            let lp = to_loci(self, &l_id.pattern);
            let rp = to_loci(self, &r_id.pattern);
            for p in eq_args.iter_mut() {
                p.0 = self.k.fixed_var[p.0 as usize].skel_const_nr;
                p.1 = self.k.fixed_var[p.1 as usize].skel_const_nr;
            }
            let id = Identify {
                abs_nr: 1 + self.d.identifications.len() as i32,
                article: self.d.article_id.clone(),
                constr_kind: kind,
                primary_list: tl,
                pattern: [lp, rp],
                eq_args,
            };
            self.rep.out_identify(&id);
            self.d.identifications.push(id);
        } else {
            self.rep.o.el_start(EL_IDENTIFY);
            self.rep.o.attr(AT_AID, &self.d.article_id);
            self.rep.o.int_attr(AT_NR, 0);
            self.rep.o.attr(AT_CONSTR_KIND, &[kind]);
            self.rep.o.attr_end();
            self.rep.o.el1(EL_ERROR_IDENTIFY);
            self.rep.o.el_end(EL_IDENTIFY);
        }
    }

    /// DefProperty (only sethood; for the other properties gPropertyCond
    /// is left as it was)
    fn def_property(&mut self) {
        let nr = self.k.cur_nr();
        self.k.in_pos();
        self.k.in_word();
        let pos = self.k.cur_pos;
        if nr == PropertyKind::Sethood as i32 {
            let mut typ = self.read_type();
            let tl = self.create_loci_list(1, self.d.d_prim_length);
            self.init_access();
            if !self.all_loci_accessible_in_typ(&tl, &typ) {
                self.k.error(pos, 100);
            }
            let set = new_standard_typ(
                IK_TYP_MODE,
                AttrCollection::new(),
                AttrCollection::new(),
                self.k.tabs.rq(RQ_SET_MODE),
                Vec::new(),
            );
            let belongs = new_pred_frm(
                IK_FRM_PRED,
                self.k.tabs.rq(RQ_BELONGS_TO),
                vec![new_var_trm(IK_TRM_BOUND, 2), new_var_trm(IK_TRM_BOUND, 1)],
                0,
            );
            self.d.property_cond = Some(new_exis(set, new_univ(typ.clone(), belongs)));
            self.k.typ_to_loci(&mut typ);
            let p = PropertyReg {
                abs_nr: 1 + self.k.properties_list.len() as i32 - self.d.reg_properties_base,
                article: self.d.article_id.clone(),
                primary_list: tl,
                property_kind: nr,
                object: typ,
            };
            self.rep.out_property_reg(&p);
            self.k.properties_list.push(p);
        }
    }

    /// Registration
    pub(super) fn registration(&mut self) {
        let pos = self.k.in_pos();
        self.max_arg_nbr = 2 * MAX_ARG_NBR;
        self.d.definiendum_args = Vec::new();
        let saved = self.save_level();
        self.open_def();
        self.rep.o.el_start(EL_REGISTRATION_BLOCK);
        self.rep.out_pos_as_attrs(pos);
        self.rep.o.attr_end();
        self.k.mark_terms_in_tt_coll();
        let saved_entry = self.k.g.last_entry.take();
        self.k.g.gen_count = 0;
        self.k.g.dem_base = self.k.g.var_nbr;
        self.d.definition_list = Vec::new();
        while self.k.cur_kind() != IK_MSC_END_BLOCK {
            for c in self.d.corr_cond.iter_mut().skip(1) {
                *c = None;
            }
            self.k.it_typ = None;
            match self.k.cur_kind() {
                IK_ITM_GENERALIZATION => self.exportable(|a| a.parametrization()),
                IK_ITM_CLU_REGISTERED => {
                    self.registration_item(EL_REGISTRATION, |a| a.def_existential_cluster())
                }
                IK_ITM_CLU_CONDITIONAL => {
                    self.registration_item(EL_REGISTRATION, |a| a.def_conditional_cluster())
                }
                IK_ITM_CLU_FUNCTOR => {
                    self.registration_item(EL_REGISTRATION, |a| a.def_functor_cluster());
                    self.round_up_items();
                }
                IK_ID_FUNCTORS => self.registration_item(EL_IDENTIFY_REGISTRATION, |a| {
                    a.def_identify(IK_TRM_FUNCTOR)
                }),
                IK_ID_PREDICATES => self
                    .registration_item(EL_IDENTIFY_REGISTRATION, |a| a.def_identify(IK_FRM_PRED)),
                IK_ID_ATTRIBUTES => self
                    .registration_item(EL_IDENTIFY_REGISTRATION, |a| a.def_identify(IK_FRM_ATTR)),
                IK_REDUCE_FUNCTORS => {
                    self.registration_item(EL_REDUCTION_REGISTRATION, |a| a.def_reduction())
                }
                IK_PROPERTY => {
                    self.rep.o.el_start0(EL_PROPERTY_REGISTRATION);
                    self.exportable(|a| a.def_property());
                    let f = self.d.property_cond.clone().expect("gPropertyCond is nil");
                    self.justify(0, 0, &f);
                    self.rep.o.el_end(EL_PROPERTY_REGISTRATION);
                }
                _ => self.statement(),
            }
            self.display_line();
        }
        let pos = self.k.in_pos();
        self.k.in_word();
        self.rep.out_end_pos(pos);
        self.rep.o.el_end(EL_REGISTRATION_BLOCK);
        let round_up =
            !self.k.conditional_cluster_ext.is_empty() || !self.k.functor_cluster_ext.is_empty();
        self.d.definiendum_args = Vec::new();
        self.close_def();
        self.dispose_level(saved, saved_entry);
        self.max_arg_nbr = MAX_ARG_NBR;
        if round_up {
            let mut nz = self.k.non_zero_typ.take().expect("NonZeroTyp is nil");
            self.k.typ_round_up(&mut nz);
            self.k.non_zero_typ = Some(nz);
            for i in 0..self.k.registered_cluster.len() {
                let (prim, ct, up) = {
                    let c = &self.k.registered_cluster[i];
                    (
                        c.primaries.clone(),
                        c.cluster_type.clone(),
                        c.consequent.upper.borrow().clone(),
                    )
                };
                self.k.set_loc_arg_typ(&prim);
                let up = self.k.round_up_with(up, &ct);
                *self.k.registered_cluster[i].consequent.upper.borrow_mut() = up;
                self.k.free_term_collection();
            }
        }
        self.k.remove_terms_from_tt_coll();
    }

    /// An item of a registration block: `f` as an exportable item, then
    /// Correctness, within the element `el`
    fn registration_item(&mut self, el: &[u8], f: impl FnOnce(&mut Analyzer)) {
        self.rep.o.el_start0(el);
        self.exportable(f);
        self.correctness();
        self.rep.o.el_end(el);
    }

    /// Notation
    pub(super) fn notation(&mut self) {
        let pos = self.k.in_pos();
        self.d.definiendum_args = Vec::new();
        let saved = self.save_level();
        self.open_def();
        self.rep.o.el_start(EL_NOTATION_BLOCK);
        self.rep.out_pos_as_attrs(pos);
        self.rep.o.attr_end();
        self.k.mark_terms_in_tt_coll();
        let saved_entry = self.k.g.last_entry.take();
        self.k.g.gen_count = 0;
        self.k.g.dem_base = self.k.g.var_nbr;
        self.d.definition_list = Vec::new();
        while self.k.cur_kind() != IK_MSC_END_BLOCK {
            self.k.it_typ = None;
            let mut nk = None;
            self.d.which_one = 0;
            self.d.superfluous = 0;
            match self.k.cur_kind() {
                IK_ITM_GENERALIZATION => self.exportable(|a| a.parametrization()),
                IK_ITM_DEF_MODE => {
                    self.exportable(|a| a.notat_mode_pattern());
                    nk = Some(NotationKind::Mode);
                }
                IK_ITM_DEF_PRED => {
                    self.exportable(|a| a.notat_pred_pattern());
                    nk = Some(NotationKind::Predicate);
                }
                IK_ITM_DEF_PR_ATTR => {
                    self.exportable(|a| a.notat_pred_attribute_pattern());
                    nk = Some(NotationKind::Attribute);
                }
                IK_ITM_DEF_FUNC => {
                    self.exportable(|a| a.notat_func_pattern());
                    nk = Some(NotationKind::Functor);
                }
                _ => self.statement(),
            }
            self.display_line();
            if let Some(nk) = nk {
                let i = nk.index();
                let n = (self.k.notat[i].len() + self.k.notat_ext[i].len()) as i32;
                let p = self.k.notat_ext[i].last().expect("no extension pattern");
                self.rep.out_pattern(p, n);
            }
        }
        let pos = self.k.in_pos();
        self.k.in_word();
        self.rep.out_end_pos(pos);
        self.rep.o.el_end(EL_NOTATION_BLOCK);
        self.d.definiendum_args = Vec::new();
        self.close_def();
        self.dispose_level(saved, saved_entry);
    }
}

// ---------------------------------------------------------------------
// Structures

impl Analyzer {
    /// SetStruct
    fn set_struct(&self, t: &mut Trm) {
        if t.sort != IK_TRM_LOCUS {
            return;
        }
        let nr = t.var_nr();
        let pl = self.d.prim_length;
        if nr <= pl {
            return;
        }
        let i = (nr - pl) as usize;
        *t = match &self.d.select_representation[i] {
            None => new_loc_func_trm(IK_TRM_SELECTOR, self.d.selector_nr[i], formal_args(pl + 1)),
            Some(r) => {
                let (n, args) = r.func();
                new_loc_func_trm(IK_TRM_SELECTOR, n, args.clone())
            }
        };
    }

    /// AnalyzeSelector: the selector of Notat[noSelector] (not the
    /// extension) with the format `select` fitting `args`
    fn analyze_selector(&mut self, args: TrmList, select: i32) -> (i32, TrmList) {
        let nk = NotationKind::Selector.index();
        for k in (0..self.k.notat[nk].len()).rev() {
            let p = &self.k.notat[nk][k];
            if p.form_nr != select {
                continue;
            }
            let (pt, vis, nr) = (p.prim_types.clone(), p.visible.clone(), p.rconstr_nr);
            if self.k.check_types(&pt, &vis, &args) {
                let mut l = self.k.create_arg_list(pt.len());
                remove_qua(&mut l);
                return (nr, l);
            }
        }
        (0, args)
    }

    /// The selector of the prefix `prefix` with the format `form_nr`
    /// (FixedVar[g.VarNbr] gets the prefix type; Pascal disposes it
    /// afterwards, the pointer is left dangling)
    fn prefix_selector(&mut self, prefix: &Typ, form_nr: i32) -> (i32, TrmList) {
        let v = self.k.g.var_nbr;
        self.k.fixed_var[v as usize].typ = Some(prefix.clone());
        self.analyze_selector(vec![new_var_trm(IK_TRM_CONSTANT, v)], form_nr)
    }

    /// The last pattern pushed to Notat[nk] (Items^[Count+fExtCount-1])
    fn push_ext(&mut self, p: Pattern) {
        let i = p.kind.index();
        self.k.notat_ext[i].push(p);
    }

    /// DefStruct
    fn def_struct(&mut self) {
        let c_sel = ConstructorsKind::Selector;
        let c_str = ConstructorsKind::StructMode;
        let c_agg = ConstructorsKind::Aggregate;
        let c_att = ConstructorsKind::Attribute;
        let clen = |a: &Analyzer, c: ConstructorsKind| a.k.tabs.constr[c.index()].len() as i32;
        self.k.in_pos();
        self.k.in_word();
        let old_sel_nbr = clen(self, c_sel) as usize;
        let mut prefixes: Vec<Typ> = Vec::new();
        while self.k.cur_kind() == IK_MSC_PREFIX {
            let t = self.read_type();
            self.k.in_word();
            if t.sort == IK_TYP_STRUCT {
                if !t.lower.items.is_empty() {
                    self.k.err_imm(90);
                }
                prefixes.push(t);
            } else {
                self.k.err_imm(ERR_NON_STRUCT_PREFIX);
            }
        }
        // the structure mode
        let mut p = self.get_pattern(NotationKind::StructMode);
        self.check_access(&mut p);
        p.rconstr_kind = b'L';
        p.rconstr_nr = clen(self, c_str);
        self.push_ext(p);
        let struct_typ = new_standard_typ(
            IK_TRM_AGGREG,
            AttrCollection::new(),
            AttrCollection::new(),
            clen(self, c_str),
            formal_args(self.d.d_prim_length),
        );
        self.d.prim_length = self.d.d_prim_length;
        let var_base = self.k.g.var_nbr;
        let gen_base = self.k.g.gen_count;
        let field_base = self.d.prim_nbr;
        // the fields
        self.get_qualified_list(-1);
        let mut select_func_typ = vec![None];
        for j in 1..=self.k.g.var_nbr - var_base {
            let mut t = self.fixed_typ(var_base + j).clone();
            self.k.g.gen_count += 1;
            let gc = self.k.g.gen_count;
            self.k.fixed_var[(var_base + j) as usize].skel_const_nr = gc;
            self.d.locus_as_const[gc as usize] = var_base + j;
            self.k.typ_to_loci(&mut t);
            select_func_typ.push(Some(t));
        }
        self.k.g.gen_count -= self.k.g.var_nbr - var_base;
        self.param_decl(var_base);
        // the aggregate
        let mut p = self.new_pattern(NotationKind::Aggregate);
        self.init_access();
        for j in field_base + 1..=self.d.prim_nbr {
            self.d.loci_occ[j as usize] = true;
        }
        p.form_nr = self.k.cur_nr();
        self.k.in_pos();
        self.k.in_word();
        p.prim_types = self.prim_types();
        p.visible = (self.d.prim_length + 1..=self.d.d_prim_length).collect();
        self.check_access(&mut p);
        if self.k.notat_ext[NotationKind::StructMode.index()]
            .last()
            .unwrap()
            .form_nr
            == 0
        {
            p.form_nr = 0;
        }
        p.rconstr_kind = IK_TRM_AGGREG;
        p.rconstr_nr = clen(self, c_agg);
        let abs = 1 + clen(self, c_agg) - self.d.constr_base[c_agg.index()];
        let mut con = self.k.constr_for_pattern(
            c_agg,
            abs,
            &self.d.article_id,
            &p.prim_types,
            Some(&struct_typ),
        );
        con.aggregate.as_mut().unwrap().aggreg_base = self.d.prim_length;
        self.push_ext(p);
        self.k.tabs.constr[c_agg.index()].push(con);
        self.renew_primaries(self.d.prim_length);
        self.k.g.var_nbr = var_base;
        self.k.g.gen_count = gen_base;
        // the common locus of "abstract" and the selectors
        self.append_locus(struct_typ.clone());
        let mut aggr_coll = Vec::new();
        let mut struct_coll = Vec::new();
        let mut pref_coll: Vec<Vec<i32>> = prefixes
            .iter()
            .map(|t| {
                self.k
                    .tabs
                    .at(c_str, t.mod_nr)
                    .structure
                    .as_ref()
                    .unwrap()
                    .fields
                    .clone()
            })
            .collect();
        // the forgetful functor
        let mut p = self.new_pattern(NotationKind::ForgetFunctor);
        p.form_nr = self.k.cur_nr();
        self.k.in_pos();
        self.k.in_word();
        p.prim_types = self.prim_types();
        p.visible = vec![self.d.d_prim_length];
        p.rconstr_kind = IK_TRM_SUB_AGREG;
        p.rconstr_nr = clen(self, c_str);
        self.push_ext(p);
        // the selectors
        let mut sel_func_nr = 0usize;
        self.d
            .select_representation
            .iter_mut()
            .for_each(|x| *x = None);
        let mut struct_selectors: Vec<i32> = Vec::new();
        while self.k.cur_kind() == IK_TRM_SELECTOR {
            let mut p = self.get_pattern(NotationKind::Selector);
            if set_has(&struct_selectors, p.form_nr) {
                self.k.err_imm(ERR_FIELD_HOMONIMY);
            }
            set_insert(&mut struct_selectors, p.form_nr);
            self.check_access(&mut p);
            self.k.in_word();
            sel_func_nr += 1;
            let mut sel_typ = select_func_typ[sel_func_nr]
                .take()
                .expect("lSelectFuncTyp entry is nil");
            within_typ(&mut sel_typ, &mut |t| self.set_struct(t));
            let mut selector_nr = None;
            for pref in 0..prefixes.len() {
                let (snr, args) = self.prefix_selector(&prefixes[pref].clone(), p.form_nr);
                if snr == 0 {
                    continue;
                }
                self.d.select_representation[sel_func_nr] =
                    Some(new_loc_func_trm(IK_TRM_SELECTOR, snr, args.clone()));
                let ct = self.k.tabs.at(c_sel, snr).typ().clone();
                let st = self.k.inst_typ_k(&ct, &args);
                self.d.superfluous = 0;
                self.to_const_typ(&mut sel_typ);
                if !eq_typ(&self.k.tabs, &sel_typ, &st) {
                    self.k.err_imm(ERR_FIELD_TYPE_INCONSISTENT);
                }
                for llpref in pref + 1..prefixes.len() {
                    self.k.g.var_nbr += 1;
                    let v = self.k.g.var_nbr as usize;
                    self.rep.fixed_var_ident[v] = 0;
                    let (llnr, llargs) = self.prefix_selector(&prefixes[llpref].clone(), p.form_nr);
                    self.k.g.var_nbr -= 1;
                    if llnr != 0 {
                        if snr == llnr {
                            let mut llt = self.k.inst_typ_k(&ct, &llargs);
                            let vn = self.k.g.var_nbr;
                            within_typ(&mut llt, &mut |t| {
                                if t.sort == IK_TRM_CONSTANT && t.var_nr() > vn {
                                    *t.var_nr_mut() = vn;
                                }
                            });
                            if !eq_typ(&self.k.tabs, &sel_typ, &llt) {
                                self.k.err_imm(ERR_FIELD_TYPE_INCONSISTENT);
                            }
                            set_delete(&mut pref_coll[llpref], llnr);
                        } else {
                            self.k.err_imm(ERR_FIELD_HOMONIMY);
                        }
                    }
                }
                set_delete(&mut pref_coll[pref], snr);
                selector_nr = Some(snr);
                break;
            }
            let selector_nr = match selector_nr {
                Some(n) => n,
                None => {
                    // a new selector
                    p.rconstr_kind = IK_TRM_SELECTOR;
                    p.rconstr_nr = clen(self, c_sel);
                    let abs = 1 + clen(self, c_sel) - self.d.constr_base[c_sel.index()];
                    let con = self.k.constr_for_pattern(
                        c_sel,
                        abs,
                        &self.d.article_id,
                        &p.prim_types,
                        Some(&sel_typ),
                    );
                    self.push_ext(p);
                    self.k.tabs.constr[c_sel.index()].push(con);
                    clen(self, c_sel) - 1
                }
            };
            self.d.selector_nr[sel_func_nr] = selector_nr;
            set_insert(&mut struct_coll, selector_nr);
            aggr_coll.push(selector_nr);
        }
        for (i, pref) in prefixes.iter_mut().enumerate() {
            if !pref_coll[i].is_empty() {
                self.k.err_imm(ERR_INCOMPLETE_PREFIX);
            }
            self.k.typ_to_loci(pref);
        }
        self.k.tabs.constr[c_agg.index()]
            .last_mut()
            .unwrap()
            .aggregate
            .as_mut()
            .unwrap()
            .aggr_coll = aggr_coll;
        let abs = 1 + clen(self, c_str) - self.d.constr_base[c_str.index()];
        let spt = self.k.notat_ext[NotationKind::StructMode.index()]
            .last()
            .unwrap()
            .prim_types
            .clone();
        let mut con = self
            .k
            .constr_for_pattern(c_str, abs, &self.d.article_id, &spt, None);
        {
            let s = con.structure.as_mut().unwrap();
            s.fields = struct_coll;
            s.struct_mode_aggr_nr = clen(self, c_agg) - 1;
            s.prefixes = prefixes;
        }
        self.k.tabs.constr[c_str.index()].push(con);
        // the attribute "abstract"
        let mut p = self.new_pattern(NotationKind::Attribute);
        let abs = 1 + clen(self, c_att) - self.d.constr_base[c_att.index()];
        p.form_nr = 1;
        p.antonymic = false;
        p.prim_types = self.prim_types();
        p.visible = vec![self.k.fixed_var[self.k.g.var_nbr as usize].skel_const_nr];
        p.rconstr_kind = IK_FRM_ATTR;
        p.rconstr_nr = clen(self, c_att);
        let mut con = self.k.constr_for_pattern(
            c_att,
            abs,
            &self.d.article_id,
            &p.prim_types,
            Some(&struct_typ),
        );
        con.properties |= prop_bit(PropertyKind::Abstractness);
        self.push_ext(p);
        self.k.tabs.constr[c_att.index()].push(con);
        // the existential cluster
        let mut clu = AttrCollection::new();
        clu.insert_attr(
            &self.k.tabs,
            clen(self, c_att) - 1,
            1,
            formal_args(self.d.d_prim_length - 1),
        );
        let tl = self.create_loci_list(1, self.d.d_prim_length - 1);
        let abs = 1
            + (self.k.registered_cluster.len() + self.k.registered_cluster_ext.len()) as i32
            - self.d.reg_cluster_base;
        let art = self.d.article_id.clone();
        let rc = self.k.register_rcluster(abs, &art, &clu, tl, &struct_typ);
        self.k.registered_cluster_ext.push(rc);
        {
            let t = self.k.tabs.constr[c_agg.index()]
                .last_mut()
                .unwrap()
                .constr_typ
                .as_mut()
                .unwrap();
            t.upper = clu.clone();
            t.lower = clu;
        }
        self.renew_primaries(self.d.prim_length);
        self.k.g.var_nbr = var_base;
        self.k.g.gen_count = gen_base;
        for c in [c_att, c_str, c_agg] {
            let n = self.k.tabs.constr[c.index()].len();
            self.rep
                .out_constructor(&self.k.tabs.constr[c.index()][n - 1], n as i32 - 1);
        }
        for k in old_sel_nbr..self.k.tabs.constr[c_sel.index()].len() {
            self.rep
                .out_constructor(&self.k.tabs.constr[c_sel.index()][k], k as i32);
        }
        self.rep.o.el_start0(EL_REGISTRATION);
        self.rep
            .out_rcluster(self.k.registered_cluster_ext.last().unwrap());
        self.rep.o.el_end(EL_REGISTRATION);
    }
}
