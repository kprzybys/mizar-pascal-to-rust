// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/generato.pas (with kernel/express.pas): the
//! expressions of the .par file (LoadTerm, LoadType, LoadFormula,
//! LoadIPNColl) and their analysis (the virtual Analyze methods), which
//! identifies the patterns with the constructors and checks the types
//! of the arguments; and the globals of the unit (g, SchFuncArity,
//! SchPredArity, ReservedVar, Notat), which are fields of `Kernel`.
//!
//! The Expression objects are the enum `Exp`; Analyze is
//! `analyze_trm`, `analyze_typ` or `analyze_frm`, according to what the
//! expression is. ExpPos is `pos` (a position Pascal leaves undefined is
//! the default position; it is never used).

use crate::builtin::RQ_ANY;
use crate::correl::*;
use crate::enums::{ConstructorsKind, NotationKind, PropertyKind};
use crate::lexicon::*;
use crate::limits::MAX_VAR_NBR;
use crate::Kernel;
use mizar_parser::Position;

/// The arity records SchFuncArity and SchPredArity
#[derive(Clone, Debug, Default)]
pub struct Arity {
    pub id: i32,
    pub arity: Vec<Typ>,
}

/// The variant part of RSNREC
#[derive(Debug)]
pub enum RsnBody {
    /// 'D', 'C': SkList, SkIdents, SkOrigTyps, SkFrstConstNr
    List {
        sk_list: Vec<Typ>,
        sk_idents: Vec<i32>,
        sk_orig_typs: Vec<Typ>,
        sk_frst_const_nr: i32,
    },
    /// 'A', 'B': SkSnt, DSnt
    Snt { sk_snt: Frm, d_snt: Frm },
}

/// RSNREC (the skeleton items of a diffuse reasoning)
#[derive(Debug)]
pub struct RsnRec {
    pub previous: Option<Box<RsnRec>>,
    pub form: u8,
    pub body: RsnBody,
}

/// LevelRec. Thesis is a field of g only: the saved copies of the
/// analyzer handle it themselves (see analyzer.rs).
#[derive(Debug, Default)]
pub struct LevelRec {
    pub loc_pred_nbr: usize,
    pub loc_func_nbr: usize,
    pub var_nbr: i32,
    pub skel_const_nbr: i32,
    pub dem_base: i32,
    pub gen_count: i32,
    pub last_entry: Option<Box<RsnRec>>,
    pub err: bool,
    pub thesis: Option<Frm>,
}

/// AttrNode
#[derive(Clone, Debug)]
pub struct AttrNode {
    pub nr: i32,
    pub pos: Position,
    pub neg: bool,
    pub args: Vec<Exp>,
}

/// The Expression objects
#[derive(Clone, Debug)]
pub enum Exp {
    // terms
    /// SimpleTerm (ExpSort: bound, constant, locus)
    Simple { sort: u8, nr: i32, pos: Position },
    /// NumeralTerm
    Numeral { val: i32 },
    /// FunctorTerm (ExpSort: private, scheme functor, functor, aggregate)
    Functor {
        sort: u8,
        nr: i32,
        pos: Position,
        args: Vec<Exp>,
    },
    /// SelectorTerm
    Selector {
        nr: i32,
        pos: Position,
        arg: Box<Exp>,
    },
    /// SubAggrTerm
    SubAggr {
        nr: i32,
        pos: Position,
        arg: Box<Exp>,
    },
    /// ChoiceTerm
    Choice { pos: Position, typ: Box<Exp> },
    /// FraenkelTerm: the multipleTypeExps (identifiers, type), the
    /// sample term and the comprehension formula
    Fraenkel {
        pos: Position,
        bound: Vec<(Vec<i32>, Exp)>,
        scope: Box<Exp>,
        compr: Box<Exp>,
    },
    /// QualifiedTerm (ExpSort: qua, exactly)
    QualTrm {
        sort: u8,
        pos: Position,
        trm: Box<Exp>,
        typ: Box<Exp>,
    },
    /// ItTerm
    It,
    /// InCorrTerm
    IncorrTrm { pos: Position },
    // types
    /// TypeExp (ExpSort: mode, structure)
    TypeExp {
        sort: u8,
        nr: i32,
        pos: Position,
        args: Vec<Exp>,
    },
    /// ResDesNode
    ResDes {
        nr: i32,
        ident: i32,
        pos: Position,
        args: Vec<Exp>,
    },
    /// AttributedType
    AttrTyp {
        pos: Position,
        attrs: Vec<AttrNode>,
        subject: Box<Exp>,
    },
    /// InCorrType
    IncorrTyp { pos: Position },
    // formulas
    /// PredicateFormula (ExpSort: private, scheme predicate, predicate,
    /// ikRSFrmPred)
    Pred {
        sort: u8,
        nr: i32,
        pos: Position,
        args: Vec<Exp>,
    },
    /// MultiPredicateFormula: predicate formulas, possibly negated
    MultiPred {
        pos: Position,
        items: Vec<Exp>,
        left_args_count: i32,
    },
    /// QualifyingFormula
    QualFrm {
        pos: Position,
        trm: Box<Exp>,
        typ: Box<Exp>,
    },
    /// AttributiveFormula
    AttrFrm {
        pos: Position,
        subject: Box<Exp>,
        attrs: Vec<AttrNode>,
    },
    /// NegativeFormula
    Neg { pos: Position, arg: Box<Exp> },
    /// BinaryFormula (ExpSort: or, implies, iff, and, flex and, flex or)
    Bin {
        sort: u8,
        pos: Position,
        arg1: Box<Exp>,
        arg2: Box<Exp>,
    },
    /// QuantifiedFormula (ExpSort: for, ex)
    Quant {
        sort: u8,
        pos: Position,
        vars: Vec<i32>,
        typ: Box<Exp>,
        scope: Box<Exp>,
    },
    /// VerumFormula
    Verum { pos: Position },
    /// ThesisFormula
    Thesis { pos: Position },
    /// InCorrFormula
    IncorrFrm { pos: Position },
}

impl Exp {
    /// ExpPos
    pub fn pos(&self) -> Position {
        match self {
            Exp::Simple { pos, .. }
            | Exp::Functor { pos, .. }
            | Exp::Selector { pos, .. }
            | Exp::SubAggr { pos, .. }
            | Exp::Choice { pos, .. }
            | Exp::Fraenkel { pos, .. }
            | Exp::QualTrm { pos, .. }
            | Exp::TypeExp { pos, .. }
            | Exp::ResDes { pos, .. }
            | Exp::AttrTyp { pos, .. }
            | Exp::Pred { pos, .. }
            | Exp::MultiPred { pos, .. }
            | Exp::QualFrm { pos, .. }
            | Exp::AttrFrm { pos, .. }
            | Exp::Neg { pos, .. }
            | Exp::Bin { pos, .. }
            | Exp::Quant { pos, .. }
            | Exp::Thesis { pos }
            | Exp::IncorrTrm { pos }
            | Exp::IncorrTyp { pos }
            | Exp::Verum { pos }
            | Exp::IncorrFrm { pos } => *pos,
            _ => Position::default(),
        }
    }
}

/// ReBase: the bound variables above gQuantBase are shifted by gQuantInc
fn re_base(t: &mut Trm, base: i32, inc: i32) {
    if t.sort == IK_TRM_BOUND {
        let nr = t.var_nr_mut();
        if *nr > base {
            *nr += inc;
        }
    }
}

/// Drops the first `n` terms of a list (the loop disposing the
/// arguments before OriginLen); a list too short is a nil dereference
fn drop_first(l: Vec<Trm>, n: usize) -> Vec<Trm> {
    assert!(n <= l.len(), "nil dereference dropping arguments");
    l.into_iter().skip(n).collect()
}

impl Kernel {
    /// ExpError
    fn exp_error(&mut self, pos: Position, nr: i32) {
        self.error(pos, nr);
    }

    /// BoundVar\[nr] (a nil pointer is a nil dereference)
    pub fn bound_var_at(&self, nr: i32) -> &Typ {
        self.bound_var[nr as usize]
            .as_ref()
            .unwrap_or_else(|| panic!("BoundVar[{nr}] is nil"))
    }

    /// The fields of the pattern Notat[kind][k] that CheckTypes reads
    fn pattern_check(&mut self, kind: NotationKind, k: usize, list: &[Trm]) -> bool {
        let p = &self.notat[kind.index()][k];
        let prim = p.prim_types.clone();
        let vis = p.visible.clone();
        self.check_types(&prim, &vis, list)
    }

    // -----------------------------------------------------------------
    // The loading of expressions

    /// LoadIPNColl: the attributes of an attributive type or formula
    pub fn load_ipn_coll(&mut self) -> Vec<AttrNode> {
        let mut coll = Vec::new();
        self.in_word();
        while self.cur_kind() != b';' {
            let pos = self.in_pos();
            self.in_word();
            let neg = self.cur_kind() == b'-';
            self.in_word();
            let nr = self.cur_nr();
            let mut args = Vec::new();
            self.in_word();
            while self.cur_kind() != b';' {
                args.push(self.load_term());
                self.in_word();
            }
            coll.push(AttrNode { nr, pos, neg, args });
            self.in_word();
        }
        coll
    }

    /// The arguments up to ';' (InWord before each and after the last)
    fn load_args(&mut self) -> Vec<Exp> {
        let mut args = Vec::new();
        self.in_word();
        while self.cur_kind() != b';' {
            args.push(self.load_term());
            self.in_word();
        }
        args
    }

    /// LoadFormula
    pub fn load_formula(&mut self) -> Exp {
        let pos = self.in_pos();
        self.in_word();
        let kind = self.cur_kind();
        match kind {
            IK_FRM_PRIV_PRED | IK_FRM_SCH_PRED | IK_FRM_PRED | IK_RS_FRM_PRED => {
                let nr = self.cur_nr();
                let args = self.load_args();
                Exp::Pred {
                    sort: kind,
                    nr,
                    pos,
                    args,
                }
            }
            IK_MULT_FRM_PRED => {
                let mut items = vec![self.load_formula()];
                self.in_word();
                let left_args_count = self.cur_nr();
                self.in_word();
                while self.cur_kind() != b';' {
                    items.push(self.load_formula());
                    self.in_word();
                }
                Exp::MultiPred {
                    pos,
                    items,
                    left_args_count,
                }
            }
            IK_FRM_QUAL => {
                let trm = Box::new(self.load_term());
                let typ = Box::new(self.load_type());
                Exp::QualFrm {
                    pos: self.cur_pos,
                    trm,
                    typ,
                }
            }
            IK_FRM_ATTR => {
                let subject = Box::new(self.load_term());
                let pos = self.cur_pos;
                let attrs = self.load_ipn_coll();
                Exp::AttrFrm {
                    pos,
                    subject,
                    attrs,
                }
            }
            IK_FRM_NEG => Exp::Neg {
                pos,
                arg: Box::new(self.load_formula()),
            },
            IK_FRM_IMPLIES | IK_FRM_IFF | IK_FRM_OR | IK_FRM_CONJ | IK_FRM_FLEX_DISJ
            | IK_FRM_FLEX_CONJ => {
                let arg1 = Box::new(self.load_formula());
                let arg2 = Box::new(self.load_formula());
                Exp::Bin {
                    sort: kind,
                    pos,
                    arg1,
                    arg2,
                }
            }
            IK_FRM_UNIV | IK_FRM_EX => {
                self.in_word();
                let n = self.cur_nr();
                let mut vars = Vec::new();
                for _ in 0..n {
                    self.in_word();
                    vars.push(self.cur_nr());
                }
                let typ = Box::new(self.load_type());
                let scope = Box::new(self.load_formula());
                Exp::Quant {
                    sort: kind,
                    pos,
                    vars,
                    typ,
                    scope,
                }
            }
            IK_FRM_VERUM => Exp::Verum { pos: self.cur_pos },
            IK_FRM_THESIS => Exp::Thesis { pos: self.cur_pos },
            IK_ERROR => Exp::IncorrFrm { pos: self.cur_pos },
            k => panic!("RunTimeError 2403: LoadFormula of kind {k}"),
        }
    }

    /// LoadTerm
    pub fn load_term(&mut self) -> Exp {
        self.in_word();
        let kind = self.cur_kind();
        match kind {
            IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_LOCUS => Exp::Simple {
                sort: kind,
                nr: self.cur_nr(),
                pos: self.cur_pos,
            },
            IK_TRM_NUMERAL => {
                self.in_word();
                Exp::Numeral { val: self.cur_nr() }
            }
            IK_TRM_PRIV_FUNC | IK_TRM_SCH_FUNC | IK_TRM_FUNCTOR | IK_TRM_AGGREG => {
                let nr = self.cur_nr();
                let pos = self.in_pos();
                let args = self.load_args();
                Exp::Functor {
                    sort: kind,
                    nr,
                    pos,
                    args,
                }
            }
            IK_TRM_SELECTOR | IK_TRM_SUB_AGREG => {
                let nr = self.cur_nr();
                let pos = self.in_pos();
                let arg = Box::new(self.load_term());
                if kind == IK_TRM_SELECTOR {
                    Exp::Selector { nr, pos, arg }
                } else {
                    Exp::SubAggr { nr, pos, arg }
                }
            }
            IK_TRM_CHOICE => {
                let pos = self.in_pos();
                let typ = Box::new(self.load_type());
                Exp::Choice { pos, typ }
            }
            IK_TRM_FRAENKEL => {
                let pos = self.in_pos();
                if !self.fraenkel_term_allowed {
                    self.err_imm(259);
                }
                let mut bound = Vec::new();
                self.in_word();
                while self.cur_kind() != b';' {
                    let copies = self.cur_nr();
                    let mut idents = Vec::new();
                    for _ in 0..copies {
                        self.in_word();
                        idents.push(self.cur_nr());
                    }
                    let typ = self.load_type();
                    bound.push((idents, typ));
                    self.in_word();
                }
                let scope = Box::new(self.load_term());
                let compr = Box::new(self.load_formula());
                Exp::Fraenkel {
                    pos,
                    bound,
                    scope,
                    compr,
                }
            }
            IK_TRM_QUA | IK_TRM_EXACTLY => {
                let trm = Box::new(self.load_term());
                let typ = Box::new(self.load_type());
                let pos = self.in_pos();
                Exp::QualTrm {
                    sort: kind,
                    pos,
                    trm,
                    typ,
                }
            }
            IK_TRM_IT => Exp::It,
            IK_ERROR => Exp::IncorrTrm { pos: self.cur_pos },
            k => panic!("RunTimeError 2402: LoadTerm of kind {k}"),
        }
    }

    /// LoadType
    pub fn load_type(&mut self) -> Exp {
        let pos = self.in_pos();
        self.in_word();
        let kind = self.cur_kind();
        match kind {
            IK_TYP_MODE | IK_TYP_STRUCT => {
                let nr = self.cur_nr();
                let args = self.load_args();
                Exp::TypeExp {
                    sort: kind,
                    nr,
                    pos,
                    args,
                }
            }
            IK_EXP_RES_DES => {
                let nr = self.cur_nr();
                self.in_word();
                let ident = self.cur_nr();
                let args = self.load_args();
                Exp::ResDes {
                    nr,
                    ident,
                    pos,
                    args,
                }
            }
            IK_EXP_ATTR_TYP => {
                let attrs = self.load_ipn_coll();
                let subject = Box::new(self.load_type());
                Exp::AttrTyp {
                    pos: self.cur_pos,
                    attrs,
                    subject,
                }
            }
            IK_ERROR => Exp::IncorrTyp { pos: self.cur_pos },
            k => panic!("RunTimeError 2401: LoadType of kind {k}"),
        }
    }

    // -----------------------------------------------------------------
    // The analysis of terms

    /// AnalyzeTermList: None is InCorrTrmList (all the terms are
    /// analyzed even after an incorrect one)
    pub fn analyze_term_list(&mut self, l: &[Exp]) -> Option<Vec<Trm>> {
        let mut ok = true;
        let mut res = Vec::with_capacity(l.len());
        for e in l {
            let t = self.analyze_trm(e);
            if t.sort == IK_ERROR {
                ok = false;
            }
            res.push(t);
        }
        ok.then_some(res)
    }

    /// Analyze of the term expressions
    pub fn analyze_trm(&mut self, e: &Exp) -> Trm {
        match e {
            Exp::Simple { sort, nr, pos } => self.analyze_simple_term(*sort, *nr, *pos),
            Exp::Numeral { val } => new_var_trm(IK_TRM_NUMERAL, *val),
            Exp::Functor {
                sort,
                nr,
                pos,
                args,
            } => self.analyze_functor_term(*sort, *nr, *pos, args),
            Exp::Selector { nr, pos, arg } => self.analyze_selector_term(*nr, *pos, arg),
            Exp::SubAggr { nr, pos, arg } => self.analyze_sub_aggr_term(*nr, *pos, arg),
            Exp::Choice { typ, .. } => {
                let t = self.analyze_typ(typ);
                if t.sort == IK_ERROR {
                    return new_incor_trm();
                }
                new_choice_trm(t)
            }
            Exp::Fraenkel {
                pos,
                bound,
                scope,
                compr,
            } => self.analyze_fraenkel_term(*pos, bound, scope, compr),
            Exp::QualTrm { pos, trm, typ, .. } => {
                let proper = self.analyze_trm(trm);
                let t = self.analyze_typ(typ);
                if proper.sort == IK_ERROR || t.sort == IK_ERROR {
                    return new_incor_trm();
                }
                let pt = self.get_trm_type(&proper);
                if !self.tabs.is_wider_than(&t, pt, self.bound_var_nbr) {
                    self.exp_error(*pos, 116);
                }
                let proper = if proper.sort == IK_TRM_QUA {
                    let TrmKind::Qua { trm, .. } = proper.kind else {
                        unreachable!()
                    };
                    *trm
                } else {
                    proper
                };
                new_qua_trm(proper, t)
            }
            Exp::It => {
                if self.it_typ.as_ref().expect("ItTyp is nil").sort == IK_ERROR {
                    return new_incor_trm();
                }
                new_it_trm()
            }
            Exp::IncorrTrm { .. } => new_incor_trm(),
            _ => panic!("Analyze of a non-term expression as a term"),
        }
    }

    /// SimpleTerm.Analyze
    fn analyze_simple_term(&mut self, sort: u8, nr: i32, pos: Position) -> Trm {
        if nr == 0 {
            return new_incor_trm();
        }
        match sort {
            IK_TRM_BOUND => {
                if self.bound_var_at(nr).sort == IK_ERROR {
                    return new_incor_trm();
                }
            }
            IK_TRM_CONSTANT => {
                let fv = &self.fixed_var[nr as usize];
                if self.exportable_item && fv.skel_const_nr == 0 {
                    self.const_in_exportable_item_occ = true;
                    self.exp_error(pos, 222);
                }
                let fv = &self.fixed_var[nr as usize];
                if fv.exp {
                    let mut t = fv.def.clone().expect("FixedVar.nDef is nil");
                    let bvn = self.bound_var_nbr;
                    within_trm(&mut t, &mut |v| change_bound(v, bvn));
                    return t;
                }
                match &fv.typ {
                    None => return new_incor_trm(),
                    Some(t) if t.sort == IK_ERROR => return new_incor_trm(),
                    _ => {}
                }
            }
            IK_TRM_LOCUS => {
                let t = self.loc_arg_typ[nr as usize]
                    .as_ref()
                    .unwrap_or_else(|| panic!("LocArgTyp[{nr}] is nil"));
                if t.sort == IK_ERROR {
                    return new_incor_trm();
                }
            }
            _ => {}
        }
        new_var_trm(sort, nr)
    }

    /// FunctorTerm.Analyze
    fn analyze_functor_term(&mut self, sort: u8, nr: i32, pos: Position, args: &[Exp]) -> Trm {
        if nr == 0 {
            return new_incor_trm();
        }
        let Some(mut list) = self.analyze_term_list(args) else {
            return new_incor_trm();
        };
        match sort {
            IK_TRM_SCH_FUNC => {
                let ar = self.sch_func_arity[nr as usize].arity.clone();
                if !self.agree(&list, &ar) {
                    self.exp_error(pos, 122);
                    return new_incor_trm();
                }
                if self.cur_sch_func_typ[(nr - 1) as usize].sort == IK_ERROR {
                    return new_incor_trm();
                }
                remove_qua(&mut list);
                new_loc_func_trm(IK_TRM_SCH_FUNC, nr, list)
            }
            IK_TRM_PRIV_FUNC => {
                if self.exportable_item {
                    self.exp_error(pos, 221);
                }
                let prims = self.loc_func_def[(nr - 1) as usize].primaries.clone();
                if !self.agree(&list, &prims) {
                    self.exp_error(pos, 123);
                    return new_incor_trm();
                }
                remove_qua(&mut list);
                let mut t = self.loc_func_def[(nr - 1) as usize].func_def.clone();
                let bvn = self.bound_var_nbr;
                within_trm(&mut t, &mut |v| change_bound(v, bvn));
                let exp = self.inst_trm(&t, &list);
                new_priv_func_trm(nr, list, exp)
            }
            IK_TRM_AGGREG => {
                let kind = NotationKind::Aggregate;
                for k in (0..self.notat[kind.index()].len()).rev() {
                    if self.notat[kind.index()][k].form_nr != nr
                        || !self.pattern_check(kind, k, &list)
                    {
                        continue;
                    }
                    let p = &self.notat[kind.index()][k];
                    let (rnr, n) = (p.rconstr_nr, p.prim_types.len());
                    if rnr == 0 {
                        return new_incor_trm();
                    }
                    let mut complete = self.create_arg_list(n);
                    remove_qua(&mut complete);
                    if self.tabs.at(ConstructorsKind::Aggregate, rnr).typ().sort == IK_ERROR {
                        return new_incor_trm();
                    }
                    let t = new_loc_func_trm(IK_TRM_AGGREG, rnr, complete);
                    self.insert_term_in_tt_coll(&t);
                    return t;
                }
                self.exp_error(pos, 105);
                new_incor_trm()
            }
            IK_TRM_FUNCTOR => {
                let kind = NotationKind::Functor;
                for k in (0..self.notat[kind.index()].len()).rev() {
                    if self.notat[kind.index()][k].form_nr != nr
                        || !self.pattern_check(kind, k, &list)
                    {
                        continue;
                    }
                    let p = &self.notat[kind.index()][k];
                    let (rnr, n) = (p.rconstr_nr, p.prim_types.len());
                    if rnr == 0 {
                        return new_incor_trm();
                    }
                    let mut complete = self.create_arg_list(n);
                    remove_qua(&mut complete);
                    let c = self.tabs.at(ConstructorsKind::Functor, rnr);
                    let complete = drop_first(complete, n - c.primaries.len());
                    if c.typ().sort == IK_ERROR {
                        return new_incor_trm();
                    }
                    let mut t = new_func_trm(rnr, complete);
                    t.patt_nr = k as i32 + 1;
                    self.insert_term_in_tt_coll(&t);
                    return t;
                }
                self.exp_error(pos, 103);
                new_incor_trm()
            }
            s => panic!("FunctorTerm.Analyze of sort {s} (no result in Pascal)"),
        }
    }

    /// SelectorTerm.Analyze
    fn analyze_selector_term(&mut self, select: i32, pos: Position, arg: &Exp) -> Trm {
        let list = self.analyze_term_list(std::slice::from_ref(arg));
        let Some(list) = list else {
            return new_incor_trm();
        };
        if select == 0 {
            return new_incor_trm();
        }
        let kind = NotationKind::Selector;
        for k in (0..self.notat[kind.index()].len()).rev() {
            if self.notat[kind.index()][k].form_nr != select || !self.pattern_check(kind, k, &list)
            {
                continue;
            }
            let p = &self.notat[kind.index()][k];
            let (rnr, n) = (p.rconstr_nr, p.prim_types.len());
            let mut complete = self.create_arg_list(n);
            remove_qua(&mut complete);
            if self.tabs.at(ConstructorsKind::Selector, rnr).typ().sort == IK_ERROR {
                return new_incor_trm();
            }
            let t = new_loc_func_trm(IK_TRM_SELECTOR, rnr, complete);
            self.insert_term_in_tt_coll(&t);
            return t;
        }
        self.exp_error(pos, 126);
        new_incor_trm()
    }

    /// SubAggrTerm.Analyze
    fn analyze_sub_aggr_term(&mut self, sub_aggr: i32, pos: Position, arg: &Exp) -> Trm {
        let t = self.analyze_trm(arg);
        // NewTrmList of an incorrect term is InCorrTrmList
        if t.sort == IK_ERROR || sub_aggr == 0 {
            return new_incor_trm();
        }
        let list = vec![t];
        let kind = NotationKind::ForgetFunctor;
        for k in (0..self.notat[kind.index()].len()).rev() {
            if self.notat[kind.index()][k].form_nr != sub_aggr
                || !self.pattern_check(kind, k, &list)
            {
                continue;
            }
            let rnr = self.notat[kind.index()][k].rconstr_nr;
            let typ = self.copy_trm_type(&list[0]);
            let r = self.recon_aggreg_trm(rnr, &list[0], typ);
            if r.sort == IK_ERROR {
                self.err_imm(135);
            }
            reset_subst(&mut self.subst);
            return r;
        }
        self.exp_error(pos, 126);
        new_incor_trm()
    }

    /// FraenkelTerm.Analyze
    fn analyze_fraenkel_term(
        &mut self,
        pos: Position,
        bound: &[(Vec<i32>, Exp)],
        scope: &Exp,
        compr: &Exp,
    ) -> Trm {
        self.mark_terms_in_tt_coll();
        let r = self.analyze_fraenkel_term1(pos, bound, scope, compr);
        self.remove_terms_from_tt_coll();
        r
    }

    fn analyze_fraenkel_term1(
        &mut self,
        pos: Position,
        bound: &[(Vec<i32>, Exp)],
        scope: &Exp,
        compr: &Exp,
    ) -> Trm {
        let base = self.bound_var_nbr;
        let mut idents = Vec::new();
        for (ids, typ) in bound {
            for id in ids {
                self.bound_var_nbr += 1;
                let t = self.analyze_typ(typ);
                self.bound_var[self.bound_var_nbr as usize] = Some(t);
                idents.push(*id);
            }
        }
        let mut lscope = self.analyze_trm(scope);
        if lscope.sort == IK_ERROR {
            self.bound_var_nbr = base;
            return new_incor_trm();
        }
        if lscope.sort == IK_TRM_QUA {
            let TrmKind::Qua { trm, .. } = lscope.kind else {
                unreachable!()
            };
            lscope = *trm;
        }
        let lcompr = self.analyze_frm(compr);
        if lcompr.sort == IK_ERROR {
            self.bound_var_nbr = base;
            return new_incor_trm();
        }
        let lbvn = self.bound_var_nbr;
        self.bound_var_nbr = base;
        let mut args = Vec::new();
        for k in base + 1..=lbvn {
            let t = self.bound_var_at(k).clone();
            if t.sort == IK_ERROR {
                return new_incor_trm();
            }
            if !self.fr_op_var_type_ok(&t) {
                self.exp_error(pos, 129);
                return new_incor_trm();
            }
            args.push(t);
        }
        new_fraenkel_trm_i(lscope, lcompr, args, idents)
    }

    // -----------------------------------------------------------------
    // The analysis of types

    /// Analyze of the type expressions
    pub fn analyze_typ(&mut self, e: &Exp) -> Typ {
        match e {
            Exp::TypeExp {
                sort,
                nr,
                pos,
                args,
            } => self.analyze_type_exp(*sort, *nr, *pos, args),
            Exp::ResDes { nr, args, .. } => self.analyze_res_des(*nr, args),
            Exp::AttrTyp { attrs, subject, .. } => {
                assert!(!attrs.is_empty(), "MizAssert 2550");
                let mut t = self.analyze_typ(subject);
                self.analyze_attributes(subject.pos(), &mut t, attrs);
                t
            }
            Exp::IncorrTyp { .. } => new_incor_typ(),
            _ => panic!("Analyze of a non-type expression as a type"),
        }
    }

    /// TypeExp.Analyze
    fn analyze_type_exp(&mut self, sort: u8, nr: i32, pos: Position, args: &[Exp]) -> Typ {
        let list = self.analyze_term_list(args);
        let Some(list) = list else {
            return new_incor_typ();
        };
        if nr == 0 {
            return new_incor_typ();
        }
        match sort {
            IK_TYP_MODE => {
                let kind = NotationKind::Mode;
                for k in (0..self.notat[kind.index()].len()).rev() {
                    if self.notat[kind.index()][k].form_nr != nr
                        || !self.pattern_check(kind, k, &list)
                    {
                        continue;
                    }
                    let p = &self.notat[kind.index()][k];
                    let (rnr, n) = (p.rconstr_nr, p.prim_types.len());
                    let expansion = p.expansion.clone();
                    let mut mod_args = self.create_arg_list(n);
                    remove_qua(&mut mod_args);
                    let mut typ = match expansion {
                        None => {
                            let c = self.tabs.at(ConstructorsKind::Mode, rnr);
                            let mod_args = drop_first(mod_args, n - c.primaries.len());
                            let upper = inst_cluster(&c.typ().upper, &mod_args, self.bound_var_nbr);
                            new_standard_typ(
                                IK_TYP_MODE,
                                AttrCollection::new(),
                                upper,
                                rnr,
                                mod_args,
                            )
                        }
                        Some(exp) => self.inst_typ_k(&exp, &mod_args),
                    };
                    let mut clu = typ.upper.clone();
                    if typ.sort == IK_TYP_MODE && typ.mod_nr != self.tabs.rq(RQ_ANY) {
                        let c = self.tabs.at(ConstructorsKind::Mode, typ.mod_nr);
                        let cl = inst_cluster(&c.typ().upper, &typ.args, self.bound_var_nbr);
                        clu.enlarge_by(&self.tabs, &cl, &mut CopyCtx::plain(self.bound_var_nbr));
                    }
                    typ.upper = self.round_up_with(clu, &typ);
                    typ.patt_nr = k as i32 + 1;
                    return typ;
                }
                self.exp_error(pos, 101);
                new_incor_typ()
            }
            IK_TYP_STRUCT => {
                let kind = NotationKind::StructMode;
                for k in (0..self.notat[kind.index()].len()).rev() {
                    if self.notat[kind.index()][k].form_nr != nr
                        || !self.pattern_check(kind, k, &list)
                    {
                        continue;
                    }
                    let p = &self.notat[kind.index()][k];
                    let (rnr, n) = (p.rconstr_nr, p.prim_types.len());
                    let mut mod_args = self.create_arg_list(n);
                    remove_qua(&mut mod_args);
                    return new_standard_typ(
                        IK_TYP_STRUCT,
                        AttrCollection::new(),
                        AttrCollection::new(),
                        rnr,
                        mod_args,
                    );
                }
                self.exp_error(pos, 104);
                new_incor_typ()
            }
            s => panic!("TypeExp.Analyze of sort {s} (no result in Pascal)"),
        }
    }

    /// ResDesNode.Analyze: the reserved type with its free variables
    /// substituted (SubstVar)
    fn analyze_res_des(&mut self, nr: i32, args: &[Exp]) -> Typ {
        let mut typ = if nr != 0 {
            self.reserved_var[nr as usize]
                .clone()
                .expect("ReservedVar is nil")
        } else {
            new_incor_typ()
        };
        let mut subst = Vec::new();
        let mut failed = false;
        for a in args {
            let Exp::Simple { sort, nr, .. } = a else {
                panic!("ResDesNode: an argument is not a simple term");
            };
            subst.push((*sort, *nr));
            if *nr == 0 {
                failed = true;
            }
        }
        if failed {
            typ = new_incor_typ();
        }
        if !subst.is_empty() {
            within_typ(&mut typ, &mut |t| {
                if t.sort == IK_TRM_BOUND {
                    let nr = t.var_nr();
                    if nr <= subst.len() as i32 {
                        let (s, n) = subst[(nr - 1) as usize];
                        t.sort = s;
                        *t.var_nr_mut() = n;
                    }
                }
            });
        }
        typ
    }

    /// AnalyzeAttribute: the attribute of `item` for the subject of type
    /// `typ`, or None
    pub fn analyze_attribute(&mut self, item: &AttrNode, typ: &Typ) -> Option<Attr> {
        if typ.sort == IK_ERROR {
            return None;
        }
        self.bound_var_nbr += 1;
        assert!(
            self.bound_var_nbr as usize <= MAX_VAR_NBR,
            "OverflowError (VarIndex)"
        );
        self.bound_var[self.bound_var_nbr as usize] = Some(typ.clone());
        let Some(mut list) = self.analyze_term_list(&item.args) else {
            self.bound_var_nbr -= 1;
            return None;
        };
        list.push(new_var_trm(IK_TRM_BOUND, self.bound_var_nbr));
        let kind = NotationKind::Attribute;
        for k in (0..self.notat[kind.index()].len()).rev() {
            if item.nr != self.notat[kind.index()][k].form_nr {
                continue;
            }
            if !self.pattern_check(kind, k, &list) {
                continue;
            }
            let p = &self.notat[kind.index()][k];
            let (rnr, n, antonymic) = (p.rconstr_nr, p.prim_types.len(), p.antonymic);
            if rnr == 0 {
                break;
            }
            let c = self.tabs.at(ConstructorsKind::Attribute, rnr);
            let attr_nr = if c.which_constr_nr != 0 {
                c.which_constr_nr
            } else {
                rnr
            };
            let complete = self.create_arg_list(n - 1);
            let mut complete = drop_first(complete, c.superfluous as usize);
            remove_qua(&mut complete);
            let origin_len = c.primaries.len();
            let complete = drop_first(complete, n - origin_len);
            self.bound_var_nbr -= 1;
            return Some(Attr {
                nr: attr_nr,
                neg: antonymic as u8,
                args: complete,
                patt_nr: k as i32 + 1,
            });
        }
        self.bound_var_nbr -= 1;
        None
    }

    /// AnalyzeAttributes: the attributes `attrs` added to `typ` (which
    /// becomes incorrect when they cannot be)
    pub fn analyze_attributes(&mut self, pos: Position, typ: &mut Typ, attrs: &[AttrNode]) {
        let mut l_typ = typ.clone();
        for a in attrs.iter().rev() {
            if a.nr == 0 {
                continue;
            }
            let Some(mut attr) = self.analyze_attribute(a, &l_typ) else {
                self.error(a.pos, 115);
                continue;
            };
            if a.neg {
                attr.neg = if attr.neg == 0 { 0 } else { 1 };
            } else {
                attr.neg = if attr.neg == 0 { 1 } else { 0 };
            }
            l_typ.lower.insert(&self.tabs, attr.clone());
            if !l_typ.lower.consistent {
                self.error(pos, 95);
                typ.sort = IK_ERROR;
                return;
            }
            l_typ.upper.insert(&self.tabs, attr);
            self.typ_round_up(&mut l_typ);
        }
        for l in (0..self.registered_cluster.len()).rev() {
            reset_subst(&mut self.subst);
            let ok = {
                let cl = &self.registered_cluster[l];
                l_typ.lower.is_subset_of_es(
                    &self.tabs,
                    &mut self.subst,
                    &cl.consequent.upper.borrow(),
                    false,
                ) && comp_es_typ(&self.tabs, &mut self.subst, &cl.cluster_type, typ, false)
            };
            if ok {
                let prims = self.registered_cluster[l].primaries.clone();
                if self.check_loci_types(&prims) {
                    let mut clu = l_typ.lower.clone();
                    clu.enlarge_by(
                        &self.tabs,
                        &typ.upper,
                        &mut CopyCtx::plain(self.bound_var_nbr),
                    );
                    reset_subst(&mut self.subst);
                    let clu = self.round_up_with(clu, typ);
                    if !clu.consistent {
                        self.error(pos, 95);
                        typ.sort = IK_ERROR;
                    } else {
                        typ.lower = l_typ.lower.clone();
                        typ.upper = clu;
                    }
                    return;
                }
            }
            reset_subst(&mut self.subst);
        }
        self.error(pos, 136);
        typ.sort = IK_ERROR;
    }

    // -----------------------------------------------------------------
    // The analysis of formulas

    /// Analyze of the formula expressions
    pub fn analyze_frm(&mut self, e: &Exp) -> Frm {
        match e {
            Exp::Pred {
                sort,
                nr,
                pos,
                args,
            } => self.analyze_pred_formula(*sort, *nr, *pos, args),
            Exp::MultiPred {
                items,
                left_args_count,
                ..
            } => self.analyze_multi_pred_formula(items, *left_args_count),
            Exp::QualFrm { trm, typ, .. } => {
                let t = self.analyze_trm(trm);
                let ty = self.analyze_typ(typ);
                let mut f = new_qual_frm(t, ty);
                if let FrmKind::Qual { trm, .. } = &mut f.kind {
                    if trm.sort == IK_TRM_QUA {
                        let TrmKind::Qua { trm: inner, .. } =
                            std::mem::replace(&mut trm.kind, TrmKind::Uniq)
                        else {
                            unreachable!()
                        };
                        *trm = inner;
                    }
                }
                f
            }
            Exp::AttrFrm { subject, attrs, .. } => {
                let t = self.analyze_trm(subject);
                if t.sort == IK_ERROR {
                    return new_incor_frm();
                }
                let mut conjuncts = Vec::new();
                let mut err = false;
                for a in attrs {
                    match self.analyze_attr_frm(a, t.clone()) {
                        None => {
                            self.error(a.pos, 106);
                            err = true;
                        }
                        Some(f) => conjuncts.push(f),
                    }
                }
                if err {
                    new_incor_frm()
                } else {
                    new_conj_frm(conjuncts)
                }
            }
            Exp::Neg { arg, .. } => {
                let f = self.analyze_frm(arg);
                new_neg_dis(f)
            }
            Exp::Bin {
                sort, arg1, arg2, ..
            } => {
                let f1 = self.analyze_frm(arg1);
                let f2 = self.analyze_frm(arg2);
                match *sort {
                    IK_FRM_OR => new_disj(f1, f2),
                    IK_FRM_IMPLIES => new_impl(f1, f2),
                    IK_FRM_IFF => new_bicond(f1, f2),
                    IK_FRM_CONJ => new_conj(f1, f2),
                    IK_FRM_FLEX_CONJ => self.process_ellipses(f1, f2, true),
                    IK_FRM_FLEX_DISJ => self.process_ellipses(f1, f2, false),
                    s => panic!("BinaryFormula.Analyze of sort {s} (no result in Pascal)"),
                }
            }
            Exp::Quant {
                sort,
                vars,
                typ,
                scope,
                ..
            } => self.analyze_quantified_formula(*sort, vars, typ, scope),
            Exp::Verum { .. } => new_verum(),
            Exp::Thesis { pos } => match &self.g.thesis {
                None => {
                    self.exp_error(*pos, 65);
                    new_incor_frm()
                }
                Some(t) => cp_frm(t),
            },
            Exp::IncorrFrm { .. } => new_incor_frm(),
            _ => panic!("Analyze of a non-formula expression as a formula"),
        }
    }

    /// QuantifiedFormula.Analyze
    fn analyze_quantified_formula(
        &mut self,
        sort: u8,
        vars: &[i32],
        typ: &Exp,
        scope: &Exp,
    ) -> Frm {
        self.mark_terms_in_tt_coll();
        let base = self.bound_var_nbr;
        self.bound_var_nbr += vars.len() as i32;
        let q = self.analyze_typ(typ);
        assert!(self.bound_var_nbr as usize <= MAX_VAR_NBR, "MizAssert 2543");
        for i in base + 1..=self.bound_var_nbr {
            let inc = i - base - 1;
            let mut t = q.clone();
            within_typ(&mut t, &mut |v| re_base(v, base, inc));
            self.bound_var[i as usize] = Some(t);
        }
        let mut f = self.analyze_frm(scope);
        if sort == IK_FRM_EX {
            f = new_neg_dis(f);
        }
        for i in (base + 1..=self.bound_var_nbr).rev() {
            let t = self.bound_var_at(i).clone();
            f = new_univ_i(vars[(i - base - 1) as usize], t, f);
        }
        if sort == IK_FRM_EX {
            f = new_neg_dis(f);
        }
        self.bound_var_nbr = base;
        self.remove_terms_from_tt_coll();
        f
    }

    /// AnalyzePredicateFormula
    fn analyze_predicate_formula(&mut self, pos: Position, list: &[Trm], nr: i32) -> Frm {
        let kind = NotationKind::Predicate;
        for k in (0..self.notat[kind.index()].len()).rev() {
            if self.notat[kind.index()][k].form_nr != nr || !self.pattern_check(kind, k, list) {
                continue;
            }
            let p = &self.notat[kind.index()][k];
            let (rnr, n, antonymic) = (p.rconstr_nr, p.prim_types.len(), p.antonymic);
            if rnr == 0 {
                return new_incor_frm();
            }
            let args = self.create_arg_list(n);
            let origin_len = self
                .tabs
                .at(ConstructorsKind::Predicate, rnr)
                .primaries
                .len();
            let mut args = drop_first(args, n - origin_len);
            remove_qua(&mut args);
            let f = new_pred_frm(IK_FRM_PRED, rnr, args, k as i32 + 1);
            return if antonymic { new_neg(f) } else { f };
        }
        self.error(pos, 102);
        new_incor_frm()
    }

    /// PredicateFormula.Analyze
    fn analyze_pred_formula(&mut self, sort: u8, nr: i32, pos: Position, args: &[Exp]) -> Frm {
        match sort {
            IK_FRM_PRIV_PRED => {
                if self.exportable_item {
                    self.exp_error(pos, 220);
                }
                let list = self.analyze_term_list(args);
                let Some(mut list) = list else {
                    return new_incor_frm();
                };
                if nr == 0 {
                    return new_incor_frm();
                }
                let prims = self.loc_pred_def[(nr - 1) as usize].primaries.clone();
                if !self.agree(&list, &prims) {
                    self.exp_error(pos, 121);
                    return new_incor_frm();
                }
                remove_qua(&mut list);
                let mut f1 = cp_frm(&self.loc_pred_def[(nr - 1) as usize].pred_def);
                let bvn = self.bound_var_nbr;
                within_frm(&mut f1, &mut |v| change_bound(v, bvn));
                let exp = self.inst_frm(&f1, &list);
                new_loc_pred_frm(nr, list, exp)
            }
            IK_FRM_SCH_PRED => {
                let list = self.analyze_term_list(args);
                let Some(mut list) = list else {
                    return new_incor_frm();
                };
                if nr == 0 {
                    return new_incor_frm();
                }
                let ar = self.sch_pred_arity[nr as usize].arity.clone();
                if !self.agree(&list, &ar) {
                    self.exp_error(pos, 120);
                    return new_incor_frm();
                }
                remove_qua(&mut list);
                new_pred_frm(IK_FRM_SCH_PRED, nr, list, 0)
            }
            IK_FRM_PRED => {
                let list = self.analyze_term_list(args);
                let Some(list) = list else {
                    return new_incor_frm();
                };
                if nr == 0 {
                    return new_incor_frm();
                }
                self.analyze_predicate_formula(pos, &list, nr)
            }
            s => panic!("PredicateFormula.Analyze of sort {s} (no result in Pascal)"),
        }
    }

    /// MultiPredicateFormula.Analyze
    fn analyze_multi_pred_formula(&mut self, items: &[Exp], left_args_count: i32) -> Frm {
        let split = |e: &Exp| -> (bool, i32, Position, Vec<Exp>) {
            let (neg, e) = match e {
                Exp::Neg { arg, .. } => (true, &**arg),
                e => (false, e),
            };
            match e {
                Exp::Pred { nr, pos, args, .. } => (neg, *nr, *pos, args.clone()),
                _ => panic!("MultiPredicateFormula: not a predicate formula"),
            }
        };
        let (neg, nr, pos, args) = split(&items[0]);
        let list = self.analyze_term_list(&args);
        let Some(list) = list else {
            return new_incor_frm();
        };
        if nr == 0 {
            return new_incor_frm();
        }
        let mut result = self.analyze_predicate_formula(pos, &list, nr);
        if result.sort == IK_ERROR {
            return result;
        }
        if neg {
            result = new_neg(result);
        }
        let mut list = drop_first(list, left_args_count as usize);
        for item in &items[1..] {
            let (neg, nr, pos, args) = split(item);
            let r = self.analyze_term_list(&args);
            let Some(r) = r else {
                return new_incor_frm();
            };
            if nr == 0 {
                return new_incor_frm();
            }
            let mut l2 = list.clone();
            l2.extend(r.iter().cloned());
            let mut f = self.analyze_predicate_formula(pos, &l2, nr);
            if f.sort == IK_ERROR {
                return f;
            }
            if neg {
                f = new_neg(f);
            }
            result = new_conj(result, f);
            list = r;
        }
        result
    }

    /// AnalyzeAttrFrm: the attributive formula of one attribute, or None
    fn analyze_attr_frm(&mut self, item: &AttrNode, subject: Trm) -> Option<Frm> {
        let list = self.analyze_term_list(&item.args);
        let Some(mut list) = list else {
            return Some(new_incor_frm());
        };
        list.push(subject);
        if item.nr > 0 {
            let kind = NotationKind::Attribute;
            for k in (0..self.notat[kind.index()].len()).rev() {
                let p = &self.notat[kind.index()][k];
                if p.form_nr != item.nr || p.rconstr_nr <= 0 || !self.pattern_check(kind, k, &list)
                {
                    continue;
                }
                let p = &self.notat[kind.index()][k];
                let (rnr, n, antonymic) = (p.rconstr_nr, p.prim_types.len(), p.antonymic);
                let mut args = self.create_arg_list(n);
                remove_qua(&mut args);
                let origin_len = self
                    .tabs
                    .at(ConstructorsKind::Attribute, rnr)
                    .primaries
                    .len();
                let args = drop_first(args, n - origin_len);
                let f1 = new_pred_frm(IK_FRM_ATTR, rnr, args, k as i32 + 1);
                let (attr_nr, a) = self.tabs.adjust_attr_frm(&f1);
                let f2 = new_pred_frm(IK_FRM_ATTR, attr_nr, a.to_vec(), k as i32 + 1);
                return Some(if antonymic != item.neg {
                    Frm {
                        sort: IK_FRM_NEG,
                        patt_nr: 0,
                        kind: FrmKind::Neg { arg: Box::new(f2) },
                    }
                } else {
                    f2
                });
            }
        }
        None
    }

    /// FrOpVarTypeOK (identify): whether the type of a Fraenkel variable
    /// has the sethood property
    pub fn fr_op_var_type_ok(&mut self, t: &Typ) -> bool {
        if t.sort == IK_TYP_MODE
            && self
                .tabs
                .at(ConstructorsKind::Mode, t.mod_nr)
                .has_property(PropertyKind::Sethood)
        {
            return true;
        }
        self.is_sethood_type(t)
    }

    /// is_SethoodType (identify)
    fn is_sethood_type(&mut self, t: &Typ) -> bool {
        for i in 0..self.properties_list.len() {
            let p = &self.properties_list[i];
            if p.property_kind != PropertyKind::Sethood as i32
                || !self.tabs.typ_reachable(&p.object, t)
            {
                continue;
            }
            reset_subst(&mut self.subst);
            let obj = p.object.clone();
            let prims = p.primary_list.clone();
            let Some(l) = self.tabs.widening_of_ref(&obj, t, self.bound_var_nbr) else {
                continue;
            };
            if comp_es_typ(&self.tabs, &mut self.subst, &obj, &l, false)
                && obj
                    .lower
                    .is_subset_of_es(&self.tabs, &mut self.subst, &l.upper, true)
                && self.check_loci_types(&prims)
            {
                return true;
            }
        }
        false
    }
}
