// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/analyzer.pas (with ANALYZER_REPORT): procedure Analyze
//! and what it calls for the items outside definitional blocks
//! (reservations, schemes, theorems, statements and their proofs). It
//! reads the .par file the transfer pass writes and writes article.xml
//! through `OutVrfFile`.
//!
//! The definitional blocks (Definition, Registration, Notation and what
//! only they reach) are in the submodule `defs`.
//!
//! The globals of the unit are the fields of `Analyzer`; `g` and the
//! other globals of generato and correl are fields of `Kernel`. Pascal
//! saves LevelRec by value (`L:=g`): here the saved record is
//! `SavedLevel` plus the chain LastEntry, which is taken from g while
//! saved, and the thesis, which each caller saves as Pascal leaves it
//! (see `dispose_level`).

use crate::builtin::{RQ_ANY, RQ_EQUALS_TO};
use crate::correl::*;
use crate::generato::{Exp, RsnBody, RsnRec};
use crate::identify::DefPart;
use crate::iocorrel::OutVrfFile;
use crate::justhan::{Inference, IterStep, Reference};
use crate::lexicon::*;
use crate::limits::{MAX_ARG_NBR, MAX_FUNC_VAR_NBR, MAX_PRED_VAR_NBR, MAX_RES_NBR, MAX_VAR_NBR};
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::Position;

pub(crate) mod defs;

/// MaxExpansionNbr
const MAX_EXPANSION_NBR: usize = 20;

/// NatFunc (sorted by the key, with counts)
type NatFunc = Vec<(i32, i32)>;

/// NatFunc.Up
fn nat_up(f: &mut NatFunc, x: i32) {
    match f.binary_search_by_key(&x, |p| p.0) {
        Ok(i) => f[i].1 += 1,
        Err(i) => f.insert(i, (x, 1)),
    }
}

/// NatFunc.Add
fn nat_add(f: &mut NatFunc, other: &NatFunc) {
    for &(x, y) in other {
        match f.binary_search_by_key(&x, |p| p.0) {
            Ok(i) => f[i].1 += y,
            Err(i) => f.insert(i, (x, y)),
        }
    }
}

/// PropositionObj
struct Proposition {
    lab_nr: i32,
    lab_id: i32,
    pos: Position,
    sentence: Frm,
}

/// The scalar part of a saved LevelRec (L:=g with the counts of
/// LocPredDef and LocFuncDef)
#[derive(Clone, Copy)]
struct SavedLevel {
    loc_pred_nbr: usize,
    loc_func_nbr: usize,
    var_nbr: i32,
    skel_const_nbr: i32,
    dem_base: i32,
    gen_count: i32,
    err: bool,
}

/// Decompose: the first conjunct and the rest (verum if none)
fn decompose(f: Frm) -> (Frm, Frm) {
    if f.sort != IK_FRM_CONJ {
        return (f, new_verum());
    }
    let mut f = f;
    let FrmKind::Conj { conjuncts } = &mut f.kind else {
        unreachable!()
    };
    let head = conjuncts.remove(0);
    // Pascal reads Items^[1] after AtDelete(0): the slot still holds the
    // second conjunct, which is the remaining one
    if conjuncts.len() == 1 {
        let tail = conjuncts.pop().unwrap();
        return (head, tail);
    }
    (head, f)
}

/// SpreadLocPred: the private predicates are replaced by their
/// expansions (also through a negation, when the expansion is a
/// negation)
fn spread_loc_pred(f: Frm) -> Frm {
    let mut a = f;
    loop {
        while a.sort == IK_FRM_PRIV_PRED {
            a = a.into_pred_exp();
        }
        if a.sort == IK_FRM_NEG && a.neg_arg_ref().sort == IK_FRM_PRIV_PRED {
            let mut l1 = a.neg_arg_ref().pred_exp_ref();
            while l1.sort == IK_FRM_PRIV_PRED {
                l1 = l1.pred_exp_ref();
            }
            if l1.sort == IK_FRM_NEG {
                let mut l = a.into_neg_arg();
                while l.sort == IK_FRM_PRIV_PRED {
                    l = l.into_pred_exp();
                }
                a = l.into_neg_arg();
            }
        }
        if a.sort != IK_FRM_PRIV_PRED {
            return a;
        }
    }
}

fn univ_parts(f: &Frm) -> (&Typ, &Frm) {
    match &f.kind {
        FrmKind::Univ { typ, scope, .. } => (typ, scope),
        _ => panic!("not a universal formula"),
    }
}

fn into_univ_scope(f: Frm) -> Frm {
    match f.kind {
        FrmKind::Univ { scope, .. } => *scope,
        _ => panic!("not a universal formula"),
    }
}

/// ChangeFixedToBound
fn change_fixed_to_bound(t: &mut Trm, var_nbr: i32, fixed_base: i32) {
    match t.sort {
        IK_TRM_BOUND => *t.var_nr_mut() += var_nbr - fixed_base,
        IK_TRM_CONSTANT if t.var_nr() > fixed_base => {
            t.sort = IK_TRM_BOUND;
            *t.var_nr_mut() -= fixed_base;
        }
        _ => {}
    }
}

/// ChangeSkFixedToBound
fn change_sk_fixed_to_bound(t: &mut Trm, list_count: i32, frst_const_nr: i32) {
    match t.sort {
        IK_TRM_BOUND => *t.var_nr_mut() += list_count,
        IK_TRM_CONSTANT if t.var_nr() > frst_const_nr => {
            t.sort = IK_TRM_BOUND;
            *t.var_nr_mut() -= frst_const_nr;
        }
        _ => {}
    }
}

/// NewUnivList
fn new_univ_list(fl: &[Typ], ids: &[i32], f: Frm) -> Frm {
    if f.sort == IK_ERROR {
        return new_incor_frm();
    }
    let mut f = f;
    for k in (0..fl.len()).rev() {
        f = new_univ_i(ids[k], fl[k].clone(), f);
    }
    f
}

/// NewUnivList1
fn new_univ_list1(fl: &[Typ], ids: &[i32], f: Frm, frst_const_nr: i32) -> Frm {
    if f.sort == IK_ERROR {
        return new_incor_frm();
    }
    let mut f = f;
    let mut count = fl.len() as i32;
    within_frm(&mut f, &mut |t| {
        change_sk_fixed_to_bound(t, count, frst_const_nr)
    });
    for k in (0..fl.len()).rev() {
        count -= 1;
        let mut t = fl[k].clone();
        within_typ(&mut t, &mut |v| {
            change_sk_fixed_to_bound(v, count, frst_const_nr)
        });
        f = new_univ_i(ids[k], t, f);
    }
    f
}

/// The analyzer: the kernel state, the report and the globals of the
/// unit analyzer
pub struct Analyzer {
    pub k: Kernel,
    /// AReport
    pub rep: OutVrfFile,
    /// Verifying
    pub verifying: bool,
    /// AxiomsAllowed (mizenv)
    pub axioms_allowed: bool,
    res_nbr: usize,
    any_typ: Typ,
    /// gFixedBase
    fixed_base: i32,
    sch_pred_nbr: usize,
    cur_sch_func_nbr: usize,
    /// gConstErr
    const_err: bool,
    /// gMaxArgNbr
    max_arg_nbr: usize,
    /// The globals of the definitional blocks
    pub(crate) d: defs::DefState,
}

impl Analyzer {
    /// DisplayLine(CurPos.Line, ErrorNbr) after an item (shown only by a
    /// program that sets the front end's progress, see errhan::progress)
    #[inline]
    pub(crate) fn display_line(&mut self) {
        mizar_parser::errhan::progress(self.k.cur_pos.line, self.k.err.error_nbr);
    }

    pub fn new(k: Kernel, rep: OutVrfFile, verifying: bool, axioms_allowed: bool) -> Analyzer {
        Analyzer {
            k,
            rep,
            verifying,
            axioms_allowed,
            res_nbr: 0,
            any_typ: new_incor_typ(),
            fixed_base: 0,
            sch_pred_nbr: 0,
            cur_sch_func_nbr: 0,
            const_err: false,
            max_arg_nbr: MAX_ARG_NBR,
            d: defs::DefState::default(),
        }
    }

    // -----------------------------------------------------------------
    // g and its saving

    fn thesis(&self) -> &Frm {
        self.k.g.thesis.as_ref().expect("g.Thesis is nil")
    }

    fn take_thesis(&mut self) -> Frm {
        self.k.g.thesis.take().expect("g.Thesis is nil")
    }

    fn set_thesis(&mut self, f: Frm) {
        self.k.g.thesis = Some(f);
    }

    /// L:=g; L.LocPredNbr:=LocPredDef.Count; L.LocFuncNbr:=LocFuncDef.Count
    fn save_level(&self) -> SavedLevel {
        let g = &self.k.g;
        SavedLevel {
            loc_pred_nbr: self.k.loc_pred_def.len(),
            loc_func_nbr: self.k.loc_func_def.len(),
            var_nbr: g.var_nbr,
            skel_const_nbr: g.skel_const_nbr,
            dem_base: g.dem_base,
            gen_count: g.gen_count,
            err: g.err,
        }
    }

    /// DisposeLevel: g:=f (the thesis is left to the caller; the
    /// disposed FixedVar values stay readable as in Pascal)
    fn dispose_level(&mut self, f: SavedLevel, last_entry: Option<Box<RsnRec>>) {
        self.k.loc_pred_def.truncate(f.loc_pred_nbr);
        self.k.loc_func_def.truncate(f.loc_func_nbr);
        let g = &mut self.k.g;
        g.var_nbr = f.var_nbr;
        g.skel_const_nbr = f.skel_const_nbr;
        g.dem_base = f.dem_base;
        g.gen_count = f.gen_count;
        g.err = f.err;
        g.last_entry = last_entry;
        self.k.remove_terms_from_tt_coll();
    }

    // -----------------------------------------------------------------
    // Reading

    fn read_sentence(&mut self, negate: bool) -> Frm {
        self.k.bound_var_nbr = 0;
        let e = self.k.load_formula();
        let f = self.k.analyze_frm(&e);
        if negate {
            new_neg_dis(f)
        } else {
            f
        }
    }

    fn read_type(&mut self) -> Typ {
        self.k.bound_var_nbr = 0;
        let e = self.k.load_type();
        self.k.analyze_typ(&e)
    }

    fn strip_qua(t: Trm) -> Trm {
        if t.sort == IK_TRM_QUA {
            let TrmKind::Qua { trm, .. } = t.kind else {
                unreachable!()
            };
            *trm
        } else {
            t
        }
    }

    fn read_term(&mut self) -> Trm {
        self.k.bound_var_nbr = 0;
        let e = self.k.load_term();
        let t = self.k.analyze_trm(&e);
        Self::strip_qua(t)
    }

    /// AnalizeArgTypeList
    fn analize_arg_type_list(&mut self) -> Vec<Typ> {
        let mut coll: Vec<Exp> = Vec::new();
        self.k.in_word();
        while self.k.cur_kind() != b';' {
            coll.push(self.k.load_type());
            self.k.in_word();
        }
        let mut l = Vec::with_capacity(coll.len());
        for (n, e) in coll.iter().enumerate() {
            if n >= self.max_arg_nbr {
                panic!("OverflowError 937");
            }
            self.k.bound_var_nbr = 0;
            let t = self.k.analyze_typ(e);
            self.k.loc_arg_typ[n + 1] = Some(t.clone());
            l.push(t);
        }
        l
    }

    fn read_propositions(&mut self) -> Vec<Proposition> {
        let mut c = Vec::new();
        while self.k.cur_kind() != b';' {
            let lab_nr = self.k.cur_nr();
            let lab_id = self.k.in_int();
            let pos = self.k.in_pos();
            self.k.in_word();
            let sentence = self.read_sentence(false);
            c.push(Proposition {
                lab_nr,
                lab_id,
                pos,
                sentence,
            });
            self.k.in_word();
        }
        c
    }

    fn conjugate_propositions(c: &[Proposition]) -> Frm {
        let mut f = new_verum();
        for p in c {
            f = new_conj(f, cp_frm(&p.sentence));
        }
        f
    }

    fn out_propositions(&mut self, c: &[Proposition]) {
        for p in c {
            self.rep.out_propos(p.lab_nr, p.lab_id, p.pos, &p.sentence);
        }
    }

    // -----------------------------------------------------------------
    // Schemes

    /// SchemeBody: returns gSchemeThesis
    fn scheme_body(&mut self) -> Frm {
        self.k.in_word();
        let sch_id = self.k.in_int();
        self.rep.o.el_start(EL_SCHEME_BLOCK);
        self.rep.out_pos_as_attrs(self.k.cur_pos);
        self.rep.o.int_attr(AT_SCHEME_NR, self.k.cur_nr());
        self.rep.o.int_attr(AT_VID, sch_id);
        self.rep.o.attr_end();
        self.k.in_pos();
        self.k.in_word();
        self.sch_pred_nbr = 0;
        self.cur_sch_func_nbr = 0;
        self.k.cur_sch_func_typ.clear();
        while self.k.cur_kind() != b';' {
            match self.k.cur_kind() {
                IK_TRM_SCH_FUNC => {
                    let mut n = 0;
                    while self.k.cur_kind() != b';' {
                        n += 1;
                        let nr = self.k.cur_nr();
                        self.k.sch_func_arity[self.cur_sch_func_nbr + n].id = nr;
                        self.k.in_word();
                    }
                    assert!(
                        self.cur_sch_func_nbr + n <= MAX_FUNC_VAR_NBR,
                        "MizAssert 2616"
                    );
                    let typs = self.analize_arg_type_list();
                    self.k.in_word();
                    let typ = self.read_type();
                    for kk in 1..=n {
                        let i = self.cur_sch_func_nbr + kk;
                        self.k.sch_func_arity[i].arity = typs.clone();
                        self.rep.o.el_start(EL_SCHEME_FUNC_DECL);
                        self.rep.o.int_attr(AT_NR, i as i32);
                        self.rep.o.int_attr(AT_VID, self.k.sch_func_arity[i].id);
                        self.rep.o.attr_end();
                        self.rep.out_arg_types(&typs);
                        self.rep.out_type(&typ);
                        self.rep.o.el_end(EL_SCHEME_FUNC_DECL);
                        self.k.cur_sch_func_typ.push(typ.clone());
                    }
                    self.cur_sch_func_nbr += n;
                    self.k.in_word();
                }
                IK_FRM_SCH_PRED => {
                    let mut n = 0;
                    while self.k.cur_kind() != b';' {
                        n += 1;
                        let nr = self.k.cur_nr();
                        self.k.sch_pred_arity[self.sch_pred_nbr + n].id = nr;
                        self.k.in_word();
                    }
                    assert!(self.sch_pred_nbr + n <= MAX_PRED_VAR_NBR, "MizAssert 2517");
                    let typs = self.analize_arg_type_list();
                    for kk in 1..=n {
                        let i = self.sch_pred_nbr + kk;
                        self.rep.o.el_start(EL_SCHEME_PRED_DECL);
                        self.rep.o.int_attr(AT_NR, i as i32);
                        self.rep.o.int_attr(AT_VID, self.k.sch_pred_arity[i].id);
                        self.rep.o.attr_end();
                        self.rep.out_arg_types(&typs);
                        self.rep.o.el_end(EL_SCHEME_PRED_DECL);
                        self.k.sch_pred_arity[i].arity = typs.clone();
                    }
                    self.sch_pred_nbr += n;
                    self.k.in_word();
                }
                k => panic!("RunTimeError 2064: SchemeBody of kind {k}"),
            }
        }
        self.k.in_word();
        let thesis = self.read_sentence(false);
        self.k.in_word();
        let conds = self.read_propositions();
        self.rep.o.el_start0(EL_SCHEME_PREMISES);
        self.out_propositions(&conds);
        self.rep.o.el_end(EL_SCHEME_PREMISES);
        thesis
    }

    fn scheme(&mut self) {
        self.k.in_pos();
        self.k.mark_terms_in_tt_coll();
        self.k.exportable_item = true;
        self.k.const_in_exportable_item_occ = false;
        let thesis = self.scheme_body();
        self.k.exportable_item = false;
        self.k.const_in_exportable_item_occ = false;
        self.k.in_word();
        self.demonstration(0, 0, &thesis);
        self.k.cur_sch_func_typ.clear();
        self.rep.out_end_pos(self.k.cur_pos);
        self.rep.o.el_end(EL_SCHEME_BLOCK);
        self.k.remove_terms_from_tt_coll();
    }

    // -----------------------------------------------------------------
    // Fixed variables

    /// xFormula
    fn x_formula(&mut self, f: Frm) -> Frm {
        let mut f = new_neg_dis(f);
        for kk in (self.fixed_base + 1..=self.k.g.var_nbr).rev() {
            let t = self.k.fixed_var[kk as usize]
                .typ
                .as_ref()
                .expect("FixedVar.nTyp is nil");
            if t.sort == IK_ERROR {
                return new_incor_frm();
            }
            let t = t.clone();
            f = new_univ_i(self.rep.fixed_var_ident[kk as usize], t, f);
        }
        let (vn, fb) = (self.k.g.var_nbr, self.fixed_base);
        within_frm(&mut f, &mut |t| change_fixed_to_bound(t, vn, fb));
        new_neg_dis(f)
    }

    /// GetQualifiedList (skel_const_nr 0) and GetConstQualifiedList (-1)
    fn get_qualified_list(&mut self, skel_const_nr: i32) {
        self.fixed_base = self.k.g.var_nbr;
        self.k.in_word();
        while self.k.cur_kind() == b'Q' {
            let nbr = self.k.g.var_nbr;
            let n = self.k.cur_nr();
            self.k.g.var_nbr += n;
            for i in 1..=n {
                self.k.in_word();
                self.rep.fixed_var_ident[(nbr + i) as usize] = self.k.cur_nr();
            }
            let typ = self.read_type();
            for i in nbr + 1..=self.k.g.var_nbr {
                let fv = &mut self.k.fixed_var[i as usize];
                fv.skel_const_nr = skel_const_nr;
                fv.typ = Some(typ.clone());
                fv.exp = false;
            }
            self.k.in_word();
        }
    }

    fn write_qualified(&mut self) {
        for i in self.fixed_base + 1..=self.k.g.var_nbr {
            let t = self.k.fixed_var[i as usize]
                .typ
                .as_ref()
                .expect("FixedVar.nTyp is nil");
            self.rep
                .out_type_with_id(t, self.rep.fixed_var_ident[i as usize]);
        }
    }

    /// CheckLocConst over a formula or type: gConstErr
    fn check_loc_const_frm(&mut self, f: &Frm) -> bool {
        let mut err = false;
        let mut f = f.clone();
        let (fv, dem_base) = (&self.k.fixed_var, self.k.g.dem_base);
        within_frm(&mut f, &mut |t| {
            if t.sort == IK_TRM_CONSTANT {
                let nr = t.var_nr();
                if fv[nr as usize].skel_const_nr == 0 && nr > dem_base {
                    err = true;
                }
            }
        });
        err
    }

    fn check_loc_const_typ(&mut self, typ: &Typ) -> bool {
        let mut err = false;
        let mut t = typ.clone();
        let (fv, dem_base) = (&self.k.fixed_var, self.k.g.dem_base);
        within_typ(&mut t, &mut |t| {
            if t.sort == IK_TRM_CONSTANT {
                let nr = t.var_nr();
                if fv[nr as usize].skel_const_nr == 0 && nr > dem_base {
                    err = true;
                }
            }
        });
        err
    }

    /// ChangeDeclConstToBound
    fn change_decl_const_to_bound(&self, t: &mut Trm) {
        let g = &self.k.g;
        match t.sort {
            IK_TRM_LOCUS => t.sort = IK_TRM_BOUND,
            IK_TRM_BOUND => *t.var_nr_mut() += g.gen_count,
            IK_TRM_CONSTANT => {
                let nr = t.var_nr();
                let sk = self.k.fixed_var[nr as usize].skel_const_nr;
                if nr > g.dem_base && sk != 0 {
                    *t.var_nr_mut() = sk;
                    t.sort = IK_TRM_BOUND;
                }
            }
            IK_TRM_IT => *t = new_var_trm(IK_TRM_BOUND, g.gen_count),
            _ => {}
        }
    }

    // -----------------------------------------------------------------
    // Definitional expansion and chopping

    /// Matches (identify)
    fn matches(&mut self, kind: u8, nr: i32, args: &[Trm], d: usize) -> bool {
        reset_subst(&mut self.k.subst);
        let def = &self.k.definientia[d];
        if kind != def.constr_kind || nr != def.constr_nr {
            return false;
        }
        if def.essentials.is_empty() {
            return true;
        }
        // InitEssentialsArgs (gExactly is not cleared)
        let ess = def.essentials.clone();
        let prims = def.primary_list.clone();
        let mut it = args.iter();
        for &e in &ess {
            let t = it
                .next()
                .unwrap_or_else(|| panic!("InitEssentialsArgs: nil dereference"));
            if t.sort == IK_TRM_EXACTLY {
                self.k.exactly[e as usize] = true;
            }
            self.k.subst[e as usize] = Some(std::rc::Rc::new(t.clone()));
        }
        assert!(it.next().is_none(), "MizAssert 2553");
        self.k.check_loci_types_n(&prims)
    }

    /// MakeDefiniens (identify): a formula from which the defined formula
    /// (`negated`: its negation) follows, for a `conclusion`, else one which
    /// follows from it. They differ when no case need hold (no `otherwise`).
    fn make_definiens(negated: bool, def: &crate::identify::Def, conclusion: bool) -> Frm {
        let frm = |p: &DefPart| -> Frm {
            match p {
                DefPart::Frm(f) => cp_frm(f),
                DefPart::Trm(_) => panic!("MakeDefiniens of a term definiens"),
            }
        };
        if def.partial_definientia.is_empty() {
            let mut d = frm(def
                .otherwise
                .as_ref()
                .expect("MakeDefiniens: nOtherwise is nil"));
            if negated {
                d = new_neg_dis(d);
            }
            return d;
        }
        // PASCAL-ERROR 10 (PASCAL_ERRORS.md): Pascal has no second kind
        if !conclusion && def.otherwise.is_none() {
            let mut d = new_verum();
            for p in &def.partial_definientia {
                let mut l = frm(&p.part_definiens);
                if negated {
                    l = new_neg_dis(l);
                }
                d = new_conj(d, new_impl(cp_frm(&p.guard), l));
            }
            return d;
        }
        let mut d = new_neg(new_verum());
        let mut other_guard = new_verum();
        for p in &def.partial_definientia {
            let l = if negated {
                new_conj(cp_frm(&p.guard), new_neg_dis(frm(&p.part_definiens)))
            } else {
                new_conj(cp_frm(&p.guard), frm(&p.part_definiens))
            };
            d = new_disj(d, l);
            if def.otherwise.is_some() {
                other_guard = new_conj(other_guard, new_neg_dis(cp_frm(&p.guard)));
            }
        }
        if let Some(o) = &def.otherwise {
            let l = if negated {
                new_conj(other_guard, new_neg_dis(frm(o)))
            } else {
                new_conj(other_guard, frm(o))
            };
            d = new_disj(d, l);
        }
        d
    }

    /// DefiniensObj.SpreadFrm (identify)
    fn spread_frm(&mut self, d: usize, args: TrmList, negated: bool, conclusion: bool) -> Frm {
        let def = &self.k.definientia[d];
        let mut f = Self::make_definiens(negated, &def.definiens, conclusion);
        if f.sort == IK_ERROR {
            return new_incor_frm();
        }
        if let Some(a) = &def.assumptions {
            f = if conclusion {
                new_conj(cp_frm(a), f)
            } else {
                new_neg(new_conj(cp_frm(a), new_neg(f)))
            };
        }
        self.k.inst_frm(&f, &args)
    }

    /// SpreadAtomicFormula: the number of the Definientia item used
    /// (from 1), or -1, and the expansion (incorrect if none)
    fn spread_atomic_formula(&mut self, f: Frm, conclusion: bool) -> (i32, Frm) {
        let mut negated = false;
        let mut f = spread_loc_pred(f);
        if f.sort == IK_FRM_NEG {
            f = spread_loc_pred(f.into_neg_arg());
            negated = true;
        }
        let (kind, nr, args): (u8, i32, Vec<Trm>) = match f.sort {
            IK_FRM_PRED => {
                let (nr, a) = self.k.tabs.adjust_frm(&f);
                (IK_FRM_PRED, nr, a.to_vec())
            }
            IK_FRM_ATTR => {
                let (nr, a) = self.k.tabs.adjust_attr_frm(&f);
                (IK_FRM_ATTR, nr, a.to_vec())
            }
            IK_FRM_QUAL => {
                let FrmKind::Qual { trm, typ } = &f.kind else {
                    unreachable!()
                };
                if typ.sort == IK_TYP_MODE && typ.lower.items.is_empty() {
                    let (nr, a) = self.k.tabs.adjust_typ(typ);
                    let mut a = a.to_vec();
                    a.push((**trm).clone());
                    (IK_TYP_MODE, nr, a)
                } else {
                    // lWord.Nr and lArgs are undefined; no definiens
                    // has the kind of a formula
                    (IK_FRM_QUAL, 0, Vec::new())
                }
            }
            s => (s, 0, Vec::new()),
        };
        let mut item = None;
        for i in (0..self.k.definientia.len()).rev() {
            if self.matches(kind, nr, &args, i) {
                item = Some(i);
                break;
            }
        }
        let Some(i) = item else {
            return (-1, new_incor_frm());
        };
        let n = self.k.definientia[i].primary_list.len();
        let list = self.k.create_arg_list(n);
        (i as i32 + 1, self.spread_frm(i, list, negated, conclusion))
    }

    /// Chopped: cuts `form` from the front of g.Thesis
    fn chopped(&mut self, form: Frm, conclusion: bool) -> (bool, NatFunc) {
        let mut defs = NatFunc::new();
        if self.thesis().sort == IK_ERROR {
            return (true, defs);
        }
        if form.sort == IK_ERROR {
            self.set_thesis(new_incor_frm());
            return (true, defs);
        }
        let mut form = form;
        let eq = |s: &Analyzer, a: &Frm, b: &Frm| eq_frm(&s.k.tabs, a, b);
        while form.sort != IK_FRM_VERUM {
            let (mut f_head, rest) = decompose(form);
            form = rest;
            let (mut th_head, th_rest) = decompose(self.take_thesis());
            self.set_thesis(th_rest);
            let mut done = false;
            'exp: for _ in 0..MAX_EXPANSION_NBR {
                if eq(self, &f_head, &th_head) {
                    done = true;
                    break 'exp;
                }
                loop {
                    if f_head.sort == IK_FRM_PRIV_PRED && th_head.sort == IK_FRM_PRIV_PRED {
                        match f_head.pred().0.cmp(&th_head.pred().0) {
                            std::cmp::Ordering::Less => {
                                th_head = spread_loc_pred(th_head);
                                let th = self.take_thesis();
                                let (h, t) = decompose(new_conj(th_head, th));
                                th_head = h;
                                self.set_thesis(t);
                            }
                            std::cmp::Ordering::Equal => {
                                return (false, NatFunc::new());
                            }
                            std::cmp::Ordering::Greater => {
                                f_head = spread_loc_pred(f_head);
                                let (h, t) = decompose(new_conj(f_head, form));
                                f_head = h;
                                form = t;
                            }
                        }
                    }
                    if eq(self, &f_head, &th_head) {
                        done = true;
                        break 'exp;
                    }
                    f_head = spread_loc_pred(f_head);
                    let (h, t) = decompose(new_conj(f_head, form));
                    f_head = h;
                    form = t;
                    if eq(self, &f_head, &th_head) {
                        done = true;
                        break 'exp;
                    }
                    th_head = spread_loc_pred(th_head);
                    let th = self.take_thesis();
                    let (h, t) = decompose(new_conj(th_head, th));
                    th_head = h;
                    self.set_thesis(t);
                    if eq(self, &f_head, &th_head) {
                        done = true;
                        break 'exp;
                    }
                    if f_head.sort != IK_FRM_PRIV_PRED && th_head.sort != IK_FRM_PRIV_PRED {
                        break;
                    }
                }
                let (nr, th) = self.spread_atomic_formula(th_head, conclusion);
                th_head = th;
                if nr >= 0 {
                    nat_up(&mut defs, nr);
                }
                if th_head.sort == IK_ERROR {
                    return (false, NatFunc::new());
                }
                let th = self.take_thesis();
                let (h, t) = decompose(new_conj(th_head, th));
                th_head = h;
                self.set_thesis(t);
            }
            if !done {
                return (false, NatFunc::new());
            }
        }
        (true, defs)
    }

    /// ChopVars
    fn chop_vars(&mut self, widenable: bool, conclusion: bool, pos: Position) -> NatFunc {
        let mut defs = NatFunc::new();
        if self.thesis().sort == IK_ERROR {
            return defs;
        }
        let bvn = self.k.bound_var_nbr;
        for kk in self.fixed_base + 1..=self.k.g.var_nbr {
            let mut found = false;
            for _ in 0..MAX_EXPANSION_NBR {
                let th = spread_loc_pred(self.take_thesis());
                if th.sort == IK_FRM_UNIV {
                    self.set_thesis(th);
                    found = true;
                    break;
                }
                let (nr, th) = self.spread_atomic_formula(th, conclusion);
                self.set_thesis(th);
                if nr >= 0 {
                    nat_up(&mut defs, nr);
                }
                if self.thesis().sort == IK_ERROR {
                    self.k.error(pos, 55);
                    return NatFunc::new();
                }
            }
            if !found {
                self.k.error(pos, 55);
                self.set_thesis(new_incor_frm());
                return NatFunc::new();
            }
            // ToChop
            let fb = self.fixed_base;
            let mut th = self.take_thesis();
            within_frm(&mut th, &mut |t| {
                if t.sort == IK_TRM_BOUND {
                    if t.var_nr() > 1 {
                        *t.var_nr_mut() -= 1;
                    } else {
                        t.sort = IK_TRM_CONSTANT;
                        *t.var_nr_mut() += fb;
                    }
                }
            });
            self.set_thesis(th);
            self.fixed_base += 1;
            let fv_typ = self.k.fixed_var[kk as usize]
                .typ
                .clone()
                .expect("FixedVar.nTyp is nil");
            if fv_typ.sort == IK_ERROR {
                self.set_thesis(new_incor_frm());
                return NatFunc::new();
            }
            let quantified = univ_parts(self.thesis()).0.clone();
            if widenable {
                if !self.k.tabs.is_wider_than(&quantified, fv_typ.clone(), bvn) {
                    let mut l_typ = quantified;
                    if !self.k.tabs.is_wider_than(&fv_typ, l_typ.clone(), bvn)
                        || !self.k.tabs.equal_clusters_eq_attr(&fv_typ, &l_typ)
                    {
                        self.k.error(pos, 57);
                        self.set_thesis(new_incor_frm());
                        return NatFunc::new();
                    }
                    let th = cp_frm(univ_parts(self.thesis()).1);
                    self.set_thesis(th);
                    loop {
                        let th = self.take_thesis();
                        let q = new_qual_frm(new_var_trm(IK_TRM_CONSTANT, kk), l_typ.clone());
                        self.set_thesis(new_impl(q, th));
                        l_typ = self
                            .k
                            .tabs
                            .widening(&l_typ, bvn)
                            .expect("ChopVars: nil dereference of a widening");
                        if self.k.tabs.eq_radices(&l_typ, &fv_typ) {
                            break;
                        }
                    }
                    return defs;
                }
            } else if !eq_typ(&self.k.tabs, &quantified, &fv_typ) {
                let mut l_typ = quantified;
                if !self.k.tabs.is_wider_than(&fv_typ, l_typ.clone(), bvn)
                    || !self.k.tabs.equal_clusters_eq_attr(&fv_typ, &l_typ)
                {
                    self.k.err_imm(56);
                    self.set_thesis(new_incor_frm());
                    return NatFunc::new();
                }
                let th = cp_frm(univ_parts(self.thesis()).1);
                self.set_thesis(th);
                loop {
                    let th = self.take_thesis();
                    let q = new_qual_frm(new_var_trm(IK_TRM_CONSTANT, kk), l_typ.clone());
                    self.set_thesis(new_impl(q, th));
                    match self.k.tabs.widening(&l_typ, bvn) {
                        None => return defs,
                        Some(t) => l_typ = t,
                    }
                    if self.k.tabs.eq_radices(&l_typ, &fv_typ) {
                        break;
                    }
                }
                return defs;
            }
            let th = self.take_thesis();
            self.set_thesis(into_univ_scope(th));
        }
        defs
    }

    /// ChopConcl
    fn chop_concl(&mut self, f: Frm, pos: Position) -> NatFunc {
        let (ok, defs) = self.chopped(f, true);
        if !ok {
            self.set_thesis(new_incor_frm());
            self.k.error(pos, 51);
        }
        defs
    }

    /// ChopAssum
    fn chop_assum(&mut self, f: Frm, pos: Position) -> NatFunc {
        let th = self.take_thesis();
        self.set_thesis(new_neg_dis(th));
        let (ok, defs) = self.chopped(f, false);
        if !ok {
            self.set_thesis(new_incor_frm());
            self.k.error(pos, 52);
        }
        let th = self.take_thesis();
        self.set_thesis(new_neg_dis(th));
        defs
    }

    // -----------------------------------------------------------------
    // Reasoning with a known thesis

    fn write_thesis(&mut self, defs: &NatFunc) {
        self.rep.o.el_start0(EL_THESIS);
        let th = self.k.g.thesis.as_ref().expect("g.Thesis is nil");
        self.rep.out_formula(th);
        self.rep.out_nat_func(EL_THESIS_EXPANSIONS, defs);
        self.rep.o.el_end(EL_THESIS);
    }

    /// The thesis `not flex-and` is replaced by `not` its expansion
    fn unflex_neg_thesis(&mut self) {
        let th = self.thesis();
        if th.sort == IK_FRM_NEG && th.neg_arg_ref().sort == IK_FRM_FLEX_CONJ {
            let th = self.take_thesis();
            self.set_thesis(new_neg(th.into_neg_arg().into_flex_expansion()));
        }
    }

    fn reasoning(&mut self) {
        while self.k.cur_kind() != IK_MSC_END_BLOCK {
            match self.k.cur_kind() {
                IK_ITM_GENERALIZATION => {
                    let pos = self.k.in_pos();
                    self.rep.o.el_start(EL_LET);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    if self.thesis().sort == IK_FRM_FLEX_CONJ {
                        let th = self.take_thesis();
                        self.set_thesis(th.into_flex_expansion());
                    }
                    self.get_qualified_list(0);
                    for i in self.fixed_base + 1..=self.k.g.var_nbr {
                        self.k.g.gen_count += 1;
                        self.k.fixed_var[i as usize].skel_const_nr = self.k.g.gen_count;
                    }
                    self.write_qualified();
                    self.rep.o.el_end(EL_LET);
                    let defs = self.chop_vars(false, false, pos);
                    self.write_thesis(&defs);
                }
                IK_ITM_ASSUMPTION => {
                    let pos = self.k.in_pos();
                    self.rep.o.el_start0(EL_ASSUME);
                    self.k.in_word();
                    let conds = self.read_propositions();
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_ASSUME);
                    self.k.in_word();
                    let f = Self::conjugate_propositions(&conds);
                    let defs = self.chop_assum(f, pos);
                    self.write_thesis(&defs);
                }
                IK_ITM_EX_ASSUMPTION => {
                    let var_base = self.k.g.var_nbr;
                    let pos = self.k.in_pos();
                    self.rep.o.el_start(EL_GIVEN);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    self.get_qualified_list(0);
                    let conds = self.read_propositions();
                    self.k.in_word();
                    let f = Self::conjugate_propositions(&conds);
                    let f = self.x_formula(f);
                    self.rep.out_propos(0, 0, self.k.cur_pos, &f);
                    let defs = self.chop_assum(f, pos);
                    self.write_qualified();
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_GIVEN);
                    for i in var_base + 1..=self.k.g.var_nbr {
                        self.k.fixed_var[i as usize].skel_const_nr = 0;
                    }
                    self.write_thesis(&defs);
                }
                IK_ITM_EXEMPLIF_WITH_EQ => {
                    let pos = self.k.in_pos();
                    self.rep.o.el_start(EL_TAKE_AS_VAR);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    self.k.in_word();
                    let id = self.k.cur_nr();
                    let trm = self.read_term();
                    self.fixed_base = self.k.g.var_nbr;
                    self.k.g.var_nbr += 1;
                    let v = self.k.g.var_nbr as usize;
                    assert!(v <= MAX_VAR_NBR, "MizAssert 2521");
                    self.k.fixed_var[v].exp = false;
                    self.rep.fixed_var_ident[v] = id;
                    let typ = self.k.get_trm_type(&trm);
                    self.k.fixed_var[v].typ = Some(typ);
                    self.unflex_neg_thesis();
                    let th = self.take_thesis();
                    self.set_thesis(new_neg_dis(th));
                    // the thesis is negated here: what follows from it is wanted
                    let defs = self.chop_vars(true, false, pos);
                    let th = self.take_thesis();
                    self.set_thesis(new_neg_dis(th));
                    let v = self.k.g.var_nbr as usize;
                    let t = self.k.fixed_var[v]
                        .typ
                        .as_ref()
                        .expect("FixedVar.nTyp is nil");
                    self.rep.out_type_with_id(t, self.rep.fixed_var_ident[v]);
                    self.rep.out_term(&trm);
                    self.rep.o.el_end(EL_TAKE_AS_VAR);
                    self.write_thesis(&defs);
                    self.k.in_word();
                }
                IK_ITM_SIMPLE_EXEMPLIF => {
                    let pos = self.k.in_pos();
                    self.rep.o.el_start0(EL_TAKE);
                    let trm = self.read_term();
                    self.rep.out_term(&trm);
                    self.rep.o.el_end(EL_TAKE);
                    self.fixed_base = self.k.g.var_nbr;
                    self.k.g.var_nbr += 1;
                    let v = self.k.g.var_nbr as usize;
                    let typ = self.k.get_trm_type(&trm);
                    self.rep.fixed_var_ident[v] = 0;
                    self.k.fixed_var[v].typ = Some(typ);
                    self.k.fixed_var[v].exp = false;
                    self.unflex_neg_thesis();
                    let th = self.take_thesis();
                    self.set_thesis(new_neg_dis(th));
                    // the thesis is negated here: what follows from it is wanted
                    let defs = self.chop_vars(true, false, pos);
                    let mut th = new_neg_dis(self.take_thesis());
                    let vn = self.k.g.var_nbr;
                    within_frm(&mut th, &mut |t| {
                        if t.sort == IK_TRM_CONSTANT && t.var_nr() == vn {
                            t.sort = IK_TRM_LOCUS;
                            *t.var_nr_mut() = 1;
                        }
                    });
                    // NewTrmList of an incorrect term is InCorrTrmList
                    let th = if trm.sort != IK_ERROR {
                        self.k.inst_frm(&th, &vec![trm])
                    } else {
                        new_incor_frm()
                    };
                    self.set_thesis(th);
                    self.k.g.var_nbr -= 1;
                    self.k.in_word();
                    self.write_thesis(&defs);
                }
                IK_ITM_CONCLUSION => {
                    let pos = self.k.in_pos();
                    self.rep.o.el_start0(EL_CONCLUSION);
                    self.k.in_word();
                    let f = if self.k.cur_kind() == IK_BLC_HEREBY {
                        self.here_by()
                    } else {
                        self.regular_statement()
                    };
                    let defs = self.chop_concl(f, pos);
                    self.rep.o.el_end(EL_CONCLUSION);
                    self.write_thesis(&defs);
                }
                IK_BLC_PER_CASES | IK_BLC_CASE | IK_BLC_SUPPOSE => return,
                _ => self.statement(),
            }
            self.display_line();
        }
    }

    /// LoadInferenceObj
    fn load_inference(&mut self) -> Inference {
        self.k.in_word();
        let mut inf = Inference {
            infer_sort: self.k.cur_kind(),
            ..Default::default()
        };
        inf.sch_file_nr = self.k.in_int();
        inf.scheme_nr = self.k.in_int();
        inf.linked = self.k.inf().in_bool();
        self.k.in_word();
        while self.k.cur_kind() != b';' {
            let r = match self.k.cur_kind() {
                b'l' => {
                    let lab_nr = self.k.in_int();
                    let lab_id = self.k.in_int();
                    let pos = self.k.in_pos();
                    Reference::Private {
                        lab_nr,
                        lab_id,
                        pos,
                    }
                }
                b't' => {
                    let article_nr = self.k.in_int();
                    let theo_nr = self.k.in_int();
                    let pos = self.k.in_pos();
                    Reference::Theorem {
                        article_nr,
                        theo_nr,
                        pos,
                    }
                }
                b'd' => {
                    let article_nr = self.k.in_int();
                    let def_nr = self.k.in_int();
                    let pos = self.k.in_pos();
                    Reference::Definition {
                        article_nr,
                        def_nr,
                        pos,
                    }
                }
                k => panic!("RunTimeError 1002: a reference of kind {k}"),
            };
            inf.references.push(r);
            self.k.in_word();
        }
        inf.pos = self.k.in_pos();
        inf
    }

    /// PerCasesReasoning
    fn per_cases_reasoning(&mut self) {
        self.k.in_pos();
        self.rep.o.el_start(EL_PER_CASES_REASONING);
        self.rep.out_pos_as_attrs(self.k.cur_pos);
        self.rep.o.attr_end();
        self.rep.o.el_start0(EL_BLOCK_THESIS);
        self.rep
            .out_formula(self.k.g.thesis.as_ref().expect("g.Thesis is nil"));
        self.rep.o.el_end(EL_BLOCK_THESIS);
        self.k.in_word();
        let inference = self.load_inference();
        self.k.in_word();
        let mut per_cases_frm = new_neg(new_verum());
        let c = self.save_level();
        let c_thesis = self.k.g.thesis.clone();
        let mut l_thesis = cp_frm(self.thesis());
        let mut per_cases_defs: Option<NatFunc> = Some(NatFunc::new());
        let mut itis_case = false;
        while self.k.cur_kind() != IK_MSC_END_BLOCK {
            let case_pos;
            match self.k.cur_kind() {
                IK_BLC_CASE => {
                    itis_case = true;
                    case_pos = self.k.in_pos();
                    self.rep.o.el_start(EL_CASE_BLOCK);
                    self.rep.out_pos_as_attrs(self.k.cur_pos);
                    self.rep.o.attr_end();
                    self.k.mark_terms_in_tt_coll();
                    self.k.in_word();
                    let conds = self.read_propositions();
                    self.k.in_word();
                    let l_frm = Self::conjugate_propositions(&conds);
                    per_cases_frm = new_disj(per_cases_frm, cp_frm(&l_frm));
                    if l_frm.sort == IK_ERROR {
                        l_thesis = new_incor_frm();
                    }
                    if l_thesis.sort == IK_ERROR {
                        self.set_thesis(new_incor_frm());
                    } else {
                        let (fd, rest) = decompose(new_neg_dis(l_thesis));
                        let mut first_disjunct = new_neg_dis(fd);
                        l_thesis = new_neg_dis(rest);
                        self.set_thesis(cp_frm(&first_disjunct));
                        let mut defs1;
                        loop {
                            let (ok, d) = self.chopped(cp_frm(&l_frm), true);
                            defs1 = Some(d);
                            if ok {
                                break;
                            }
                            defs1 = None;
                            let (nr, f) = self.spread_atomic_formula(first_disjunct, true);
                            first_disjunct = f;
                            if nr >= 0 {
                                // a nil lPerCasesDefs is not reached: the
                                // thesis is incorrect after the error 53
                                nat_up(per_cases_defs.as_mut().expect("lPerCasesDefs is nil"), nr);
                            }
                            if first_disjunct.sort == IK_ERROR {
                                self.k.error(case_pos, 53);
                                self.set_thesis(new_incor_frm());
                                l_thesis = new_incor_frm();
                                per_cases_defs = None;
                                break;
                            }
                            let (fd, tail) = decompose(new_neg_dis(first_disjunct));
                            first_disjunct = new_neg_dis(fd);
                            let tail = new_neg_dis(tail);
                            l_thesis = new_disj(tail, l_thesis);
                            self.set_thesis(cp_frm(&first_disjunct));
                        }
                        if let (Some(p), Some(d1)) = (per_cases_defs.as_mut(), defs1.as_ref()) {
                            nat_add(p, d1);
                        }
                    }
                    // 1:
                    let l_frm = new_impl(l_frm, cp_frm(self.thesis()));
                    self.rep.o.el_start0(EL_BLOCK_THESIS);
                    self.rep.out_formula(&l_frm);
                    self.rep.o.el_end(EL_BLOCK_THESIS);
                    self.rep.o.el_start0(EL_CASE);
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_CASE);
                    self.write_thesis(&NatFunc::new());
                }
                IK_BLC_SUPPOSE => {
                    itis_case = false;
                    case_pos = self.k.in_pos();
                    self.rep.o.el_start(EL_SUPPOSE_BLOCK);
                    self.rep.out_pos_as_attrs(self.k.cur_pos);
                    self.rep.o.attr_end();
                    let th = cp_frm(c_thesis.as_ref().expect("C.Thesis is nil"));
                    self.k.mark_terms_in_tt_coll();
                    self.k.in_word();
                    let conds = self.read_propositions();
                    self.k.in_word();
                    let l_frm = Self::conjugate_propositions(&conds);
                    let ll_thesis = new_impl(cp_frm(&l_frm), cp_frm(&th));
                    self.rep.o.el_start0(EL_BLOCK_THESIS);
                    self.rep.out_formula(&ll_thesis);
                    self.rep.o.el_end(EL_BLOCK_THESIS);
                    self.rep.o.el_start0(EL_SUPPOSE);
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_SUPPOSE);
                    self.rep.o.el_start0(EL_THESIS);
                    self.rep.out_formula(&th);
                    self.rep.out_nat_func(EL_THESIS_EXPANSIONS, &[]);
                    self.rep.o.el_end(EL_THESIS);
                    per_cases_frm = new_disj(per_cases_frm, l_frm);
                    l_thesis = cp_frm(&th);
                    self.set_thesis(th);
                }
                k => panic!("RunTimeError 2641: PerCasesReasoning of kind {k}"),
            }
            self.display_line();
            self.reasoning();
            if self.k.cur_kind() == IK_BLC_PER_CASES {
                self.per_cases_reasoning();
            } else if self.thesis().sort != IK_FRM_VERUM && self.thesis().sort != IK_ERROR {
                self.k.error(case_pos, 60);
            }
            assert!(self.k.cur_kind() == IK_MSC_END_BLOCK, "MizAssert 2310");
            self.k.in_pos();
            self.k.in_word();
            self.rep.out_end_pos(self.k.cur_pos);
            self.rep.o.el_end(if itis_case {
                EL_CASE_BLOCK
            } else {
                EL_SUPPOSE_BLOCK
            });
            self.k.g.thesis = c_thesis.clone();
            let le = self.k.g.last_entry.take();
            self.dispose_level(c, le);
        }
        self.rep.o.el_start0(EL_PER_CASES);
        self.rep.out_propos(0, 0, self.k.cur_pos, &per_cases_frm);
        self.rep.out_inference(&inference);
        self.rep.o.el_end(EL_PER_CASES);
        self.rep.o.el_start0(EL_THESIS);
        self.rep.out_formula(&l_thesis);
        self.rep.out_nat_func(
            EL_THESIS_EXPANSIONS,
            per_cases_defs.as_deref().unwrap_or(&[]),
        );
        self.rep.o.el_end(EL_THESIS);
        self.rep.out_end_pos(self.k.cur_pos);
        self.rep.o.el_end(EL_PER_CASES_REASONING);
        if itis_case && l_thesis.sort != IK_ERROR {
            if l_thesis.sort == IK_FRM_NEG {
                if l_thesis.neg_arg_ref().sort != IK_FRM_VERUM {
                    self.k.err_imm(54);
                }
            } else {
                self.k.err_imm(54);
            }
        }
    }

    /// Demonstration
    fn demonstration(&mut self, thesis_id: i32, lab_id: i32, thesis: &Frm) {
        self.rep
            .out_propos(thesis_id, lab_id, self.k.cur_pos, thesis);
        self.rep.o.el_start(EL_PROOF);
        if thesis_id != 0 {
            self.rep.o.int_attr(AT_NR, thesis_id);
            self.rep.o.int_attr(AT_VID, lab_id);
        }
        self.rep.out_pos_as_attrs(self.k.cur_pos);
        self.rep.o.attr_end();
        self.rep.o.el_start0(EL_BLOCK_THESIS);
        self.rep.out_formula(thesis);
        self.rep.o.el_end(EL_BLOCK_THESIS);
        let l = self.save_level();
        let l_thesis = self.k.g.thesis.take();
        let l_entry = self.k.g.last_entry.take();
        self.k.mark_terms_in_tt_coll();
        self.set_thesis(cp_frm(thesis));
        self.reasoning();
        if self.k.cur_kind() == IK_BLC_PER_CASES {
            self.per_cases_reasoning();
            self.k.in_pos();
            self.k.in_word();
        } else {
            self.k.in_pos();
            self.k.in_word();
            if self.thesis().sort != IK_FRM_VERUM && self.thesis().sort != IK_ERROR {
                let (mut head, rest) = decompose(self.take_thesis());
                self.set_thesis(rest);
                let mut finished = false;
                for _ in 0..MAX_EXPANSION_NBR {
                    if head.sort == IK_FRM_VERUM {
                        finished = true;
                        break;
                    }
                    let (_, h) = self.spread_atomic_formula(head, true);
                    head = h;
                    if head.sort == IK_ERROR {
                        break;
                    }
                    let th = self.take_thesis();
                    let (h, t) = decompose(new_conj(head, th));
                    head = h;
                    self.set_thesis(t);
                }
                if !finished && !self.axioms_allowed {
                    self.k.err_imm(70);
                }
            }
        }
        self.rep.out_end_pos(self.k.cur_pos);
        self.rep.o.el_end(EL_PROOF);
        self.k.g.thesis = l_thesis;
        self.dispose_level(l, l_entry);
    }

    // -----------------------------------------------------------------
    // Diffuse reasoning

    /// SkelList
    fn skel_list(&mut self, form: u8, frst: i32) {
        let mut sk_list = Vec::new();
        let mut sk_orig_typs = Vec::new();
        let mut sk_idents = Vec::new();
        for k in frst + 1..=self.k.g.var_nbr {
            let mut typ = self.k.fixed_var[k as usize]
                .typ
                .clone()
                .expect("FixedVar.nTyp is nil");
            self.const_err = self.check_loc_const_typ(&typ);
            if self.const_err {
                self.k.err_imm(50);
                typ = new_incor_typ();
            }
            if typ.sort == IK_ERROR {
                // the entry is not linked in (Pascal leaks it)
                self.k.g.err = true;
                return;
            }
            sk_orig_typs.push(typ.clone());
            within_typ(&mut typ, &mut |t| self.change_decl_const_to_bound(t));
            sk_list.push(typ);
            sk_idents.push(self.rep.fixed_var_ident[k as usize]);
        }
        let previous = self.k.g.last_entry.take();
        self.k.g.last_entry = Some(Box::new(RsnRec {
            previous,
            form,
            body: RsnBody::List {
                sk_list,
                sk_idents,
                sk_orig_typs,
                sk_frst_const_nr: frst,
            },
        }));
    }

    /// SkelSnt
    fn skel_snt(&mut self, form: u8, f: Frm) {
        self.const_err = self.check_loc_const_frm(&f);
        if self.const_err {
            self.k.err_imm(68);
            self.k.g.err = true;
            return;
        }
        if f.sort == IK_ERROR {
            self.k.g.err = true;
            return;
        }
        let d_snt = cp_frm(&f);
        let mut sk_snt = f;
        within_frm(&mut sk_snt, &mut |t| self.change_decl_const_to_bound(t));
        let previous = self.k.g.last_entry.take();
        self.k.g.last_entry = Some(Box::new(RsnRec {
            previous,
            form,
            body: RsnBody::Snt { sk_snt, d_snt },
        }));
    }

    fn diff_reasoning(&mut self) {
        while self.k.cur_kind() != IK_MSC_END_BLOCK {
            match self.k.cur_kind() {
                IK_ITM_GENERALIZATION => {
                    self.k.in_pos();
                    self.rep.o.el_start(EL_LET);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    self.get_qualified_list(0);
                    for i in self.fixed_base + 1..=self.k.g.var_nbr {
                        self.k.g.gen_count += 1;
                        self.k.fixed_var[i as usize].skel_const_nr = self.k.g.gen_count;
                    }
                    self.write_qualified();
                    self.rep.o.el_end(EL_LET);
                    self.skel_list(b'D', self.fixed_base);
                }
                IK_ITM_ASSUMPTION => {
                    self.k.in_pos();
                    self.rep.o.el_start0(EL_ASSUME);
                    self.k.in_word();
                    let conds = self.read_propositions();
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_ASSUME);
                    self.k.in_word();
                    let f = Self::conjugate_propositions(&conds);
                    self.skel_snt(b'A', f);
                }
                IK_ITM_EX_ASSUMPTION => {
                    let var_base = self.k.g.var_nbr;
                    self.k.in_pos();
                    self.rep.o.el_start(EL_GIVEN);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    self.get_qualified_list(0);
                    let conds = self.read_propositions();
                    self.k.in_word();
                    let f = Self::conjugate_propositions(&conds);
                    let f = self.x_formula(f);
                    self.rep.out_propos(0, 0, self.k.cur_pos, &f);
                    self.skel_snt(b'A', f);
                    self.write_qualified();
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_GIVEN);
                    for i in var_base + 1..=self.k.g.var_nbr {
                        self.k.fixed_var[i as usize].skel_const_nr = 0;
                    }
                }
                IK_ITM_EXEMPLIF_WITH_EQ => {
                    self.rep.o.el_start(EL_TAKE_AS_VAR);
                    self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                    self.rep.o.attr_end();
                    self.k.in_pos();
                    self.k.in_word();
                    let id = self.k.cur_nr();
                    let trm = self.read_term();
                    self.k.g.var_nbr += 1;
                    let v = self.k.g.var_nbr as usize;
                    assert!(v <= MAX_VAR_NBR, "MizAssert 2521");
                    self.k.fixed_var[v].exp = false;
                    self.rep.fixed_var_ident[v] = id;
                    let typ = self.k.get_trm_type(&trm);
                    self.rep.out_type_with_id(&typ, id);
                    self.k.fixed_var[v].typ = Some(typ);
                    self.rep.out_term(&trm);
                    self.rep.o.el_end(EL_TAKE_AS_VAR);
                    self.k.g.gen_count += 1;
                    self.k.fixed_var[v].skel_const_nr = self.k.g.gen_count;
                    self.skel_list(b'C', self.k.g.var_nbr - 1);
                    self.k.in_word();
                }
                IK_ITM_SIMPLE_EXEMPLIF => {
                    self.k.in_pos();
                    self.k.err_imm(64);
                    self.k.g.err = true;
                    self.read_term();
                    self.k.in_word();
                }
                IK_ITM_CONCLUSION => {
                    self.k.in_pos();
                    self.rep.o.el_start0(EL_CONCLUSION);
                    self.k.in_word();
                    let f = if self.k.cur_kind() == IK_BLC_HEREBY {
                        self.here_by()
                    } else {
                        self.regular_statement()
                    };
                    self.rep.o.el_end(EL_CONCLUSION);
                    self.skel_snt(b'B', f);
                }
                IK_BLC_PER_CASES | IK_BLC_CASE | IK_BLC_SUPPOSE => return,
                _ => self.statement(),
            }
            self.display_line();
        }
    }

    /// ReasResult: the result of the skeleton g.LastEntry for the final
    /// thesis `f` (the intermediate theses go to `sub_results`)
    fn reas_result(&mut self, f: Frm, sub_results: &mut Vec<Frm>) -> Frm {
        let mut l_frm = cp_frm(&f);
        if self.k.g.err {
            return new_incor_frm();
        }
        let mut f = f;
        while let Some(entry) = self.k.g.last_entry.take() {
            sub_results.push(cp_frm(&l_frm));
            let RsnRec {
                previous,
                form,
                body,
            } = *entry;
            match (form, body) {
                (b'A', RsnBody::Snt { sk_snt, d_snt }) => {
                    f = new_impl(sk_snt, f);
                    l_frm = new_impl(d_snt, l_frm);
                }
                (b'B', RsnBody::Snt { sk_snt, d_snt }) => {
                    f = new_conj(sk_snt, f);
                    l_frm = new_conj(d_snt, l_frm);
                }
                (
                    b'C',
                    RsnBody::List {
                        sk_list,
                        sk_idents,
                        sk_orig_typs,
                        sk_frst_const_nr,
                    },
                ) => {
                    f = new_neg(new_univ_list(&sk_list, &sk_idents, new_neg_dis(f)));
                    l_frm = new_neg(new_univ_list1(
                        &sk_orig_typs,
                        &sk_idents,
                        new_neg_dis(l_frm),
                        sk_frst_const_nr,
                    ));
                }
                (
                    b'D',
                    RsnBody::List {
                        sk_list,
                        sk_idents,
                        sk_orig_typs,
                        sk_frst_const_nr,
                    },
                ) => {
                    f = new_univ_list(&sk_list, &sk_idents, f);
                    l_frm = new_univ_list1(&sk_orig_typs, &sk_idents, l_frm, sk_frst_const_nr);
                }
                (k, _) => panic!("RunTimeError 2008: a skeleton item of kind {k}"),
            }
            self.k.g.last_entry = previous;
        }
        f
    }

    fn out_sub_results(&mut self, sub_results: &[Frm]) {
        for f in sub_results.iter().rev() {
            self.rep.o.el_start0(EL_THESIS);
            self.rep.out_formula(f);
            self.rep.out_nat_func(EL_THESIS_EXPANSIONS, &[]);
            self.rep.o.el_end(EL_THESIS);
        }
    }

    /// DiffPerCasesReasoning (None is the nil result of an incorrect
    /// per cases)
    fn diff_per_cases_reasoning(&mut self) -> Option<Frm> {
        self.k.in_pos();
        self.rep.o.el_start(EL_PER_CASES_REASONING);
        self.rep.out_pos_as_attrs(self.k.cur_pos);
        self.rep.o.attr_end();
        self.k.in_word();
        let inference = self.load_inference();
        self.k.in_word();
        let mut per_cases = new_neg(new_verum());
        let mut c = self.save_level();

        let result = match self.k.cur_kind() {
            IK_BLC_CASE => {
                let mut l_result = new_neg(new_verum());
                self.k.mark_terms_in_tt_coll();
                loop {
                    self.k.in_pos();
                    self.rep.o.el_start(EL_CASE_BLOCK);
                    self.rep.out_pos_as_attrs(self.k.cur_pos);
                    self.rep.o.attr_end();
                    self.k.in_word();
                    let conds = self.read_propositions();
                    self.rep.o.el_start0(EL_CASE);
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_CASE);
                    self.k.in_word();
                    let guard = Self::conjugate_propositions(&conds);
                    per_cases = new_disj(per_cases, cp_frm(&guard));
                    self.k.g.err = false;
                    let c_entry = self.k.g.last_entry.take();
                    self.skel_snt(b'B', cp_frm(&guard));
                    self.diff_reasoning();
                    let mut sub_results = Vec::new();
                    let mut l_frm = self.reas_result(new_verum(), &mut sub_results);
                    if self.k.cur_kind() == IK_BLC_PER_CASES {
                        match self.diff_per_cases_reasoning() {
                            Some(r) if r.sort != IK_ERROR => l_frm = new_conj(l_frm, r),
                            // a nil result is a nil dereference in Pascal
                            None => panic!("DiffPerCasesReasoning: nil dereference of the result"),
                            Some(_) => c.err = true,
                        }
                    }
                    self.k.in_pos();
                    self.k.in_word();
                    let ll_thesis = new_impl(guard, cp_frm(&l_frm));
                    self.rep.out_end_pos(self.k.cur_pos);
                    self.rep.o.el_start0(EL_BLOCK_THESIS);
                    self.out_sub_results(&sub_results);
                    self.rep.out_formula(&ll_thesis);
                    self.rep.o.el_end(EL_BLOCK_THESIS);
                    self.rep.o.el_end(EL_CASE_BLOCK);
                    if l_frm.sort == IK_ERROR {
                        c.err = true;
                    } else {
                        l_result = new_disj(l_result, l_frm);
                    }
                    self.dispose_level(c, c_entry);
                    if self.k.cur_kind() != IK_BLC_CASE {
                        break;
                    }
                }
                Some(l_result)
            }
            IK_BLC_SUPPOSE => {
                let mut l_result: Option<Frm> = None;
                self.k.mark_terms_in_tt_coll();
                loop {
                    self.k.in_pos();
                    self.rep.o.el_start(EL_SUPPOSE_BLOCK);
                    self.rep.out_pos_as_attrs(self.k.cur_pos);
                    self.rep.o.attr_end();
                    self.k.in_word();
                    let conds = self.read_propositions();
                    self.rep.o.el_start0(EL_SUPPOSE);
                    self.out_propositions(&conds);
                    self.rep.o.el_end(EL_SUPPOSE);
                    self.k.in_word();
                    let guard = Self::conjugate_propositions(&conds);
                    per_cases = new_disj(per_cases, cp_frm(&guard));
                    self.k.g.err = false;
                    let c_entry = self.k.g.last_entry.take();
                    self.diff_reasoning();
                    let mut sub_results = Vec::new();
                    let mut l_frm = self.reas_result(new_verum(), &mut sub_results);
                    if self.k.cur_kind() == IK_BLC_PER_CASES {
                        match self.diff_per_cases_reasoning() {
                            Some(r) if r.sort != IK_ERROR => l_frm = new_conj(l_frm, r),
                            None => panic!("DiffPerCasesReasoning: nil dereference of the result"),
                            Some(_) => c.err = true,
                        }
                    }
                    self.k.in_pos();
                    self.k.in_word();
                    let ll_thesis = new_impl(guard, cp_frm(&l_frm));
                    self.rep.out_end_pos(self.k.cur_pos);
                    self.rep.o.el_start0(EL_BLOCK_THESIS);
                    sub_results.push(l_frm);
                    self.out_sub_results(&sub_results);
                    let l_frm = sub_results.pop().unwrap();
                    self.rep.out_formula(&ll_thesis);
                    self.rep.o.el_end(EL_BLOCK_THESIS);
                    self.rep.o.el_end(EL_SUPPOSE_BLOCK);
                    if l_frm.sort == IK_ERROR {
                        c.err = true;
                    }
                    match &l_result {
                        None => l_result = Some(l_frm),
                        Some(r) => {
                            if !eq_frm(&self.k.tabs, r, &l_frm) {
                                self.k.err_imm(59);
                            }
                        }
                    }
                    self.dispose_level(c, c_entry);
                    if self.k.cur_kind() != IK_BLC_SUPPOSE {
                        break;
                    }
                }
                l_result
            }
            k => panic!("RunTimeError 2493: DiffPerCasesReasoning of kind {k}"),
        };
        self.rep.o.el_start0(EL_PER_CASES);
        self.rep.out_propos(0, 0, self.k.cur_pos, &per_cases);
        self.rep.out_inference(&inference);
        self.rep.o.el_end(EL_PER_CASES);
        self.rep.out_end_pos(self.k.cur_pos);
        self.rep.o.el_start0(EL_BLOCK_THESIS);
        match &result {
            Some(r) => self.rep.out_formula(r),
            None => self.rep.out_formula(&new_incor_frm()),
        }
        self.rep.o.el_end(EL_BLOCK_THESIS);
        self.rep.o.el_end(EL_PER_CASES_REASONING);
        result
    }

    /// DiffuseStatement
    fn diffuse_statement(&mut self, sub_results: &mut Vec<Frm>) -> Frm {
        let l = self.save_level();
        self.k.mark_terms_in_tt_coll();
        let l_entry = self.k.g.last_entry.take();
        self.k.g.err = false;
        self.k.g.gen_count = 0;
        self.k.g.dem_base = self.k.g.var_nbr;
        self.k.in_word();
        self.diff_reasoning();
        let l_result = if self.k.cur_kind() == IK_BLC_PER_CASES {
            // ReasResult reads the nil result as a formula
            self.diff_per_cases_reasoning()
                .expect("ReasResult: nil dereference of the per cases result")
        } else {
            new_verum()
        };
        let r = self.reas_result(l_result, sub_results);
        self.dispose_level(l, l_entry);
        self.k.in_pos();
        r
    }

    /// HereBy
    fn here_by(&mut self) -> Frm {
        self.k.in_pos();
        self.rep.o.el_start(EL_NOW);
        self.rep.out_pos_as_attrs(self.k.cur_pos);
        self.rep.o.attr_end();
        let mut sub_results = Vec::new();
        let f = self.diffuse_statement(&mut sub_results);
        self.k.in_word();
        self.rep.out_end_pos(self.k.cur_pos);
        self.rep.o.el_start0(EL_BLOCK_THESIS);
        self.out_sub_results(&sub_results);
        self.rep.out_formula(&f);
        self.rep.o.el_end(EL_BLOCK_THESIS);
        self.rep.o.el_end(EL_NOW);
        f
    }

    /// Justify
    fn justify(&mut self, thesis_id: i32, lab_id: i32, thesis: &Frm) {
        self.k.in_word();
        match self.k.cur_kind() {
            IK_INF_FROM => {
                self.rep
                    .out_propos(thesis_id, lab_id, self.k.cur_pos, thesis);
                let inf = self.load_inference();
                self.rep.out_inference(&inf);
                self.k.in_word();
            }
            IK_BLC_PROOF => {
                self.k.in_pos();
                self.k.in_word();
                self.demonstration(thesis_id, lab_id, thesis);
            }
            _ => {
                self.rep
                    .out_propos(thesis_id, lab_id, self.k.cur_pos, thesis);
                self.rep.o.el1(EL_SKIPPED_PROOF);
            }
        }
    }

    /// RegularStatement
    fn regular_statement(&mut self) -> Frm {
        let lab_nr = self.k.cur_nr();
        let lab_id = self.k.in_int();
        self.k.in_pos();
        self.k.in_word();
        if self.k.cur_kind() == IK_BLC_DIFFUSE {
            self.k.in_pos();
            self.rep.o.el_start(EL_NOW);
            if lab_nr != 0 {
                self.rep.o.int_attr(AT_NR, lab_nr);
                self.rep.o.int_attr(AT_VID, lab_id);
            }
            self.rep.out_pos_as_attrs(self.k.cur_pos);
            self.rep.o.attr_end();
            let mut sub_results = Vec::new();
            let f = self.diffuse_statement(&mut sub_results);
            self.k.in_word();
            self.rep.out_end_pos(self.k.cur_pos);
            self.rep.o.el_start0(EL_BLOCK_THESIS);
            self.out_sub_results(&sub_results);
            self.rep.out_formula(&f);
            self.rep.o.el_end(EL_BLOCK_THESIS);
            self.rep.o.el_end(EL_NOW);
            return f;
        }
        let l_frm = self.read_sentence(false);
        self.k.in_word();
        match self.k.cur_kind() {
            IK_INF_FROM => {
                let inf = self.load_inference();
                self.k.in_word();
                if self.k.cur_kind() == IK_ITM_ITER_EQUALITY {
                    let mut sides = None;
                    if l_frm.sort == IK_FRM_PRED {
                        let (pred, args) = self.k.tabs.adjust_frm(&l_frm);
                        if pred == self.k.tabs.rq(RQ_EQUALS_TO) {
                            sides = Some((args[0].clone(), args[1].clone()));
                        }
                    }
                    let (left_side, first) = match sides {
                        Some(s) => s,
                        None => {
                            if l_frm.sort != IK_ERROR {
                                self.k.err_imm(159);
                            }
                            (new_incor_trm(), new_incor_trm())
                        }
                    };
                    let mut steps = vec![IterStep {
                        inference: inf,
                        equated_trm: first,
                    }];
                    loop {
                        self.k.in_pos();
                        let trm = self.read_term();
                        self.k.in_word();
                        let inf = self.load_inference();
                        self.k.in_word();
                        steps.push(IterStep {
                            inference: inf,
                            equated_trm: trm,
                        });
                        if self.k.cur_kind() != IK_ITM_ITER_EQUALITY {
                            break;
                        }
                    }
                    self.rep.o.el_start(EL_ITER_EQUALITY);
                    if lab_nr != 0 {
                        self.rep.o.int_attr(AT_NR, lab_nr);
                        self.rep.o.int_attr(AT_VID, lab_id);
                    }
                    self.rep.out_pos_as_attrs(self.k.cur_pos);
                    self.rep.o.attr_end();
                    self.rep.out_term(&left_side);
                    for s in &steps {
                        self.rep.out_iter_step(s);
                    }
                    self.rep.o.el_end(EL_ITER_EQUALITY);
                    let last = steps.pop().unwrap().equated_trm;
                    new_eq_frm(&self.k.tabs, left_side, last)
                } else {
                    self.rep.out_propos(lab_nr, lab_id, self.k.cur_pos, &l_frm);
                    self.rep.out_inference(&inf);
                    l_frm
                }
            }
            IK_BLC_PROOF => {
                self.k.in_pos();
                self.k.in_word();
                self.demonstration(lab_nr, lab_id, &l_frm);
                l_frm
            }
            _ => {
                self.rep.out_propos(lab_nr, lab_id, self.k.cur_pos, &l_frm);
                self.rep.o.el1(EL_SKIPPED_PROOF);
                l_frm
            }
        }
    }

    /// Statement
    fn statement(&mut self) {
        let var_base = self.k.g.var_nbr;
        match self.k.cur_kind() {
            IK_ITM_PRIV_CONSTANT => {
                self.rep.o.el_start(EL_SET);
                self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                self.rep.o.attr_end();
                self.k.in_word();
                let id = self.k.cur_nr();
                let trm = self.read_term();
                self.k.in_word();
                self.k.g.var_nbr += 1;
                let v = self.k.g.var_nbr as usize;
                assert!(v <= MAX_VAR_NBR, "MizAssert 2520");
                self.rep.fixed_var_ident[v] = id;
                let typ = self.k.copy_trm_type(&trm);
                self.rep.out_term(&trm);
                self.rep.out_type_with_id(&typ, id);
                self.rep.o.el_end(EL_SET);
                let fv = &mut self.k.fixed_var[v];
                fv.exp = true;
                fv.def = Some(trm);
                fv.typ = Some(typ);
            }
            IK_ITM_PRIV_FUNC => {
                self.k.mark_terms_in_tt_coll();
                self.k.in_word();
                let id = self.k.cur_nr();
                self.rep.o.el_start(EL_DEF_FUNC);
                let args = self.analize_arg_type_list();
                let trm = self.read_term();
                let mut typ = self.k.get_trm_type(&trm);
                if typ.sort == IK_ERROR {
                    typ = self.any_typ.clone();
                }
                self.k.in_word();
                self.k.loc_func_def.push(FuncDef {
                    id,
                    primaries: args,
                    func_def: trm,
                    func_typ: typ,
                });
                let d = self.k.loc_func_def.last().unwrap();
                self.rep.o.int_attr(AT_NR, self.k.loc_func_def.len() as i32);
                self.rep.o.int_attr(AT_VID, id);
                self.rep.o.attr_end();
                self.rep.out_arg_types(&d.primaries);
                self.rep.out_term(&d.func_def);
                self.rep.out_type(&d.func_typ);
                self.rep.o.el_end(EL_DEF_FUNC);
                self.k.remove_terms_from_tt_coll();
            }
            IK_ITM_PRIV_PRED => {
                self.k.mark_terms_in_tt_coll();
                self.k.in_word();
                let id = self.k.cur_nr();
                self.rep.o.el_start(EL_DEF_PRED);
                let args = self.analize_arg_type_list();
                self.k.bound_var_nbr = 0;
                let f = self.read_sentence(false);
                self.k.in_word();
                self.k.remove_terms_from_tt_coll();
                self.k.loc_pred_def.push(LocPredDef {
                    id,
                    primaries: args,
                    pred_def: f,
                });
                let d = self.k.loc_pred_def.last().unwrap();
                self.rep.o.int_attr(AT_NR, self.k.loc_pred_def.len() as i32);
                self.rep.o.int_attr(AT_VID, id);
                self.rep.o.attr_end();
                self.rep.out_arg_types(&d.primaries);
                self.rep.out_formula(&d.pred_def);
                self.rep.o.el_end(EL_DEF_PRED);
            }
            IK_ITM_RECONSIDERING => {
                self.rep.o.el_start(EL_RECONSIDER);
                self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                self.rep.o.attr_end();
                let loc_base = self.k.g.var_nbr;
                self.k.in_word();
                while self.k.cur_kind() != b';' {
                    self.k.g.var_nbr += 1;
                    let v = self.k.g.var_nbr as usize;
                    assert!(v <= MAX_VAR_NBR, "MizAssert 2522");
                    self.k.bound_var_nbr = 0;
                    self.k.in_word();
                    self.rep.fixed_var_ident[v] = self.k.cur_nr();
                    let e = self.k.load_term();
                    let trm = Self::strip_qua(self.k.analyze_trm(&e));
                    self.k.fixed_var[v].exp = false;
                    self.k.fixed_var[v].def = Some(trm);
                    self.k.in_word();
                }
                self.k.in_word();
                let typ = self.read_type();
                for i in loc_base + 1..=self.k.g.var_nbr {
                    self.rep
                        .out_type_with_id(&typ, self.rep.fixed_var_ident[i as usize]);
                    let d = self.k.fixed_var[i as usize]
                        .def
                        .as_ref()
                        .expect("FixedVar.nDef is nil");
                    self.rep.out_term(d);
                }
                for i in loc_base + 1..=self.k.g.var_nbr {
                    self.k.fixed_var[i as usize].typ = Some(typ.clone());
                }
                let mut f = new_verum();
                for i in loc_base + 1..=self.k.g.var_nbr {
                    let d = self.k.fixed_var[i as usize]
                        .def
                        .clone()
                        .expect("FixedVar.nDef is nil");
                    f = new_conj(f, new_qual_frm(d, typ.clone()));
                }
                self.justify(0, 0, &f);
                self.rep.o.el_end(EL_RECONSIDER);
            }
            IK_ITM_CHOICE => {
                self.rep.o.el_start(EL_CONSIDER);
                self.rep.o.int_attr(AT_NR, self.k.g.var_nbr + 1);
                self.rep.o.attr_end();
                self.get_qualified_list(0);
                let conds = self.read_propositions();
                let f = Self::conjugate_propositions(&conds);
                let f = self.x_formula(f);
                self.justify(0, 0, &f);
                self.write_qualified();
                self.out_propositions(&conds);
                self.rep.o.el_end(EL_CONSIDER);
            }
            b'E' => {
                self.regular_statement();
            }
            k => panic!("RunTimeError 2070: Statement of kind {k}"),
        }
        for i in var_base + 1..=self.k.g.var_nbr {
            self.k.fixed_var[i as usize].skel_const_nr = 0;
        }
    }

    // -----------------------------------------------------------------
    // The items of the article

    fn reservation(&mut self) {
        self.k.bound_var_nbr = 0;
        self.rep.o.el_start0(EL_RESERVATION);
        self.k.mark_terms_in_tt_coll();
        self.k.exportable_item = true;
        self.k.const_in_exportable_item_occ = false;
        let mut idents = Vec::new();
        self.k.in_word();
        while self.k.cur_kind() != b';' {
            idents.push(self.k.cur_nr());
            self.k.in_word();
        }
        for id in idents {
            self.rep.o.el_start(EL_IDENT);
            self.rep.o.int_attr(AT_VID, id);
            self.rep.o.el_end0();
        }
        self.k.in_word();
        while self.k.cur_kind() != b';' {
            let e = self.k.load_type();
            self.k.bound_var_nbr += 1;
            let t = self.k.analyze_typ(&e);
            self.k.bound_var[self.k.bound_var_nbr as usize] = Some(t);
            self.k.in_word();
        }
        self.res_nbr += 1;
        assert!(self.res_nbr <= MAX_RES_NBR, "MizAssert 2524");
        let e = self.k.load_type();
        let t = self.k.analyze_typ(&e);
        self.rep.out_type(&t);
        self.k.reserved_var[self.res_nbr] = Some(t);
        self.k.remove_terms_from_tt_coll();
        self.k.in_word();
        self.k.bound_var_nbr = 0;
        self.k.exportable_item = false;
        self.k.const_in_exportable_item_occ = false;
        self.rep.o.el_end(EL_RESERVATION);
    }

    fn theorem(&mut self) {
        self.k.in_pos();
        self.rep.o.el_start(EL_JUSTIFIED_THEOREM);
        self.rep.out_pos_as_attrs(self.k.cur_pos);
        self.rep.o.attr_end();
        self.k.in_word();
        let lab_nr = self.k.cur_nr();
        let lab_id = self.k.in_int();
        self.k.in_pos();
        self.k.in_word();
        self.k.exportable_item = true;
        self.k.const_in_exportable_item_occ = false;
        let f = self.read_sentence(false);
        self.k.exportable_item = false;
        self.k.const_in_exportable_item_occ = false;
        self.justify(lab_nr, lab_id, &f);
        self.rep.o.el_end(EL_JUSTIFIED_THEOREM);
    }

    fn section(&mut self) {
        self.k.in_pos();
        self.rep.o.el1(EL_SECTION);
        self.k.in_word();
    }

    fn canceled(&mut self) {
        self.k.in_word();
        if self.k.cur_kind() == IK_THEOREM_CANCELED {
            self.rep.o.el_start(EL_JUSTIFIED_THEOREM);
            self.rep.out_pos_as_attrs(self.k.cur_pos);
            self.rep.o.attr_end();
            self.rep.out_propos(0, 0, self.k.cur_pos, &new_verum());
            self.rep.o.el1(EL_SKIPPED_PROOF);
            self.rep.o.el_end(EL_JUSTIFIED_THEOREM);
        } else {
            self.rep.o.el_start(EL_CANCELED);
            self.rep.o.attr(AT_KIND, &[self.k.cur_kind()]);
            self.rep.o.el_end0();
        }
        self.k.in_word();
    }

    /// Analyze: `env_file_name` and `miz_file_name` without extensions;
    /// the report is `self.rep` (opened with the XSL header by the
    /// caller), the .par file is read from `par`
    pub fn analyze(
        &mut self,
        env_file_name: &str,
        article_id: &[u8],
        miz_files: &[u8],
        par: Vec<u8>,
    ) {
        self.k.load_env_constructors(env_file_name);
        self.init_defs(article_id);
        self.any_typ = new_typ(
            IK_TYP_MODE,
            AttrCollection::new(),
            AttrCollection::new(),
            self.k.tabs.rq(RQ_ANY),
            Vec::new(),
        );
        self.res_nbr = 0;
        self.k.g.var_nbr = 0;
        self.k.g.loc_pred_nbr = 0;
        self.k.g.loc_func_nbr = 0;
        self.rep.o.el_start(EL_ARTICLE);
        self.rep.o.attr(AT_AID, article_id);
        self.rep.o.miz_quoted_attr(AT_MIZFILES, miz_files);
        self.rep.o.attr_end();
        self.k.load_sgn(env_file_name);
        if self.verifying {
            self.k.load_definitions(env_file_name);
        }
        self.k.load_properties_reg(env_file_name);
        self.init_properties_base();
        self.k.infile = Some(crate::inout::ParInStream::open(par));
        self.k.in_word();
        while self.k.cur_kind() != b'!' {
            match self.k.cur_kind() {
                IK_BLC_SECTION => self.section(),
                IK_BLC_DEFINITION => self.definition(),
                IK_BLC_REGISTRATION => self.registration(),
                IK_BLC_NOTATION => self.notation(),
                IK_ITM_RESERVATION => self.reservation(),
                IK_BLC_SCHEME => self.scheme(),
                IK_ITM_THEOREM => self.theorem(),
                IK_ITM_CANCELED => self.canceled(),
                _ => self.statement(),
            }
            self.rep.o.out_new_line();
            self.display_line();
        }
        self.k.infile = None;
        self.rep.o.el_end(EL_ARTICLE);
    }
}
