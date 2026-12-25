// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/correl.pas: the internal representation of terms,
//! types, formulas, attributes and clusters (attribute collections), the
//! constructors and the registered clusters, and the procedures the
//! environment loading reaches: copying with instantiation, comparing,
//! matching (Es...), equality (Eq...), adjusting to redefined
//! constructors, widening, the term collection (gTermCollection) and the
//! rounding up of types by functor clusters.
//!
//! Pascal pointers become owned values (terms, types and formulas are
//! trees; Copy... are `clone`s or the copy functions below where they do
//! more than cloning). The global state of the unit is in
//! [`crate::Kernel`]; the procedures that only read the constructor
//! tables and the requirements take [`Tables`]. Run-time errors
//! (RunTimeError, MizAssert, nil dereferences) are panics.
//! See PORTING_NOTES.md for what is ported and for the aliasing.

use crate::builtin::{REQUIREMENT_COUNT, RQ_ANY, RQ_SET_MODE};
use crate::enums::{
    constructor_kind, prop_bit, ConstructorsKind, PropertyKind, PropertySet, ALL_CONSTRUCTORS_KINDS,
};
use crate::lexicon::*;
use crate::limits::{MAX_ARG_NBR, MAX_ELEM_NBR, MAX_INST_TRM_NBR};
use crate::Kernel;
use mizar_numbers::RComplex;
use mizar_parser::mobjects::NatSet;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// TrmList (a nil list is the empty vector)
pub type TrmList = Vec<Trm>;

/// TrmObj and its descendants. `sort` is TrmSort; the variant is the
/// object type. (TrmInfo is always 0 in the environment and is not kept.)
#[derive(Clone, Debug)]
pub struct Trm {
    pub sort: u8,
    pub patt_nr: i32,
    pub kind: TrmKind,
}

#[derive(Clone, Debug)]
pub enum TrmKind {
    /// VarTrmObj
    Var { nr: i32 },
    /// FuncTrmObj
    Func { nr: i32, args: TrmList },
    /// LocFuncTrmObj (private functors)
    PrivFunc {
        nr: i32,
        args: TrmList,
        exp: Box<Trm>,
    },
    /// FraenkelTrmObj
    Fraenkel {
        lambda_args: Vec<Typ>,
        scope: Box<Trm>,
        compr: Box<Frm>,
        idents: Vec<i32>,
    },
    /// QuaTrmObj
    Qua { trm: Box<Trm>, typ: Box<Typ> },
    /// ChoiceTrmObj
    Choice { typ: Box<Typ> },
    /// TrmObj (it, error)
    Uniq,
    /// VarTrmObj of sort ikTrmEqConst, the term of an equality class of
    /// the equalizer (TrmS\[k].Term): shared, since Pascal's CopyTerm
    /// returns the same pointer for it, and its VarNr and TrmInfo are
    /// changed in place (UnionTrms, RenumEqClasses) for all holders
    EqConst(Rc<EqConstCell>),
}

/// The VarNr and TrmInfo of an EqConst term (see TrmKind::EqConst)
#[derive(Debug)]
pub struct EqConstCell {
    pub var_nr: Cell<i32>,
    pub trm_info: Cell<i32>,
}

/// NewVarTrm(ikTrmEqConst, var_nr) with TrmInfo `trm_info`: a new shared
/// EqConst term
pub fn new_eq_const(var_nr: i32, trm_info: i32) -> Trm {
    Trm {
        sort: IK_TRM_EQ_CONST,
        patt_nr: 0,
        kind: TrmKind::EqConst(Rc::new(EqConstCell {
            var_nr: Cell::new(var_nr),
            trm_info: Cell::new(trm_info),
        })),
    }
}

/// fTrm^.TrmInfo: kept only for EqConst terms (in the cell); the
/// equalizer keeps the TrmInfo of the occurrence terms in its arena, and
/// all other terms have 0
pub fn trm_info(t: &Trm) -> i32 {
    match &t.kind {
        TrmKind::EqConst(c) => c.trm_info.get(),
        _ => 0,
    }
}

impl Trm {
    /// VarTrmPtr(fTrm)^.VarNr
    pub fn var_nr(&self) -> i32 {
        match &self.kind {
            TrmKind::Var { nr } => *nr,
            TrmKind::EqConst(c) => c.var_nr.get(),
            _ => panic!("VarNr of a non-variable term (sort {})", self.sort),
        }
    }

    /// FuncTrmPtr(fTrm)^.FuncNr, FuncArgs (also of private functors)
    pub fn func(&self) -> (i32, &TrmList) {
        match &self.kind {
            TrmKind::Func { nr, args } | TrmKind::PrivFunc { nr, args, .. } => (*nr, args),
            _ => panic!("FuncNr of a non-functor term (sort {})", self.sort),
        }
    }

    /// LocFuncTrmPtr(fTrm)^.FuncExp
    pub fn func_exp(&self) -> &Trm {
        match &self.kind {
            TrmKind::PrivFunc { exp, .. } => exp,
            _ => panic!("FuncExp of a non-private-functor term"),
        }
    }
}

/// The loop `while fTrm^.TrmSort=ikTrmPrivFunc do if FuncExp is an error
/// then break else fTrm:=FuncExp`.
pub fn skip_priv_func(mut t: &Trm) -> &Trm {
    while t.sort == IK_TRM_PRIV_FUNC {
        if t.func_exp().sort == IK_ERROR {
            break;
        }
        t = t.func_exp();
    }
    t
}

fn is_func_like(sort: u8) -> bool {
    matches!(sort, IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG)
}

/// TypObj
#[derive(Clone, Debug)]
pub struct Typ {
    pub sort: u8,
    pub patt_nr: i32,
    pub lower: AttrCollection,
    pub upper: AttrCollection,
    pub mod_nr: i32,
    pub args: TrmList,
}

/// FrmObj and its descendants; `sort` is FrmSort.
#[derive(Clone, Debug)]
pub struct Frm {
    pub sort: u8,
    pub patt_nr: i32,
    pub kind: FrmKind,
}

#[derive(Clone, Debug)]
pub enum FrmKind {
    /// PredFrmObj (predicates, attributes, scheme predicates)
    Pred { nr: i32, args: TrmList },
    /// LocPredFrmObj
    LocPred {
        nr: i32,
        args: TrmList,
        exp: Box<Frm>,
    },
    /// QualFrmObj
    Qual { trm: Box<Trm>, typ: Box<Typ> },
    /// NegFrmObj
    Neg { arg: Box<Frm> },
    /// BinFrmObj (not produced by the environment readers)
    Bin { left: Box<Frm>, right: Box<Frm> },
    /// ConjFrmObj
    Conj { conjuncts: Vec<Frm> },
    /// UnivFrmObj
    Univ {
        var_id: i32,
        typ: Box<Typ>,
        scope: Box<Frm>,
    },
    /// UniqFrmObj (verum, thesis, error)
    Uniq,
    /// FlexFrmObj
    Flex {
        left_orig: Box<Frm>,
        right_orig: Box<Frm>,
        left_trm: Box<Trm>,
        right_trm: Box<Trm>,
        expansion: Box<Frm>,
    },
}

impl Frm {
    /// PredFrmPtr(aFrm)^.PredNr, PredArgs (also of private predicates)
    pub fn pred(&self) -> (i32, &TrmList) {
        match &self.kind {
            FrmKind::Pred { nr, args } | FrmKind::LocPred { nr, args, .. } => (*nr, args),
            _ => panic!("PredNr of a non-predicate formula (sort {})", self.sort),
        }
    }

    fn pred_exp(&self) -> &Frm {
        match &self.kind {
            FrmKind::LocPred { exp, .. } => exp,
            _ => panic!("PredExp of a non-private-predicate formula"),
        }
    }

    pub fn neg_arg(&self) -> &Frm {
        match &self.kind {
            FrmKind::Neg { arg } => arg,
            _ => panic!("NegArg of a non-negation"),
        }
    }
}

/// AttrObj. (fCollected and the sharing of attributes without arguments
/// through gAttrCollection are not reproduced: see PORTING_NOTES.md.)
#[derive(Clone, Debug)]
pub struct Attr {
    pub nr: i32,
    pub neg: u8,
    pub args: TrmList,
    pub patt_nr: i32,
}

/// MAttrCollection: sorted by CompAbsAttr, without duplicates.
#[derive(Clone, Debug)]
pub struct AttrCollection {
    pub items: Vec<Attr>,
    pub consistent: bool,
}

impl Default for AttrCollection {
    fn default() -> Self {
        AttrCollection::new()
    }
}

/// ClusterRec
#[derive(Debug)]
pub struct ClusterRec {
    pub lower: AttrCollection,
    /// The upper cluster is rounded up in place while the rounding up can
    /// read it (FunctorCluster), hence the RefCell.
    pub upper: RefCell<AttrCollection>,
}

/// RClusterObj (ClusterObj with nClusterKind = clRegistered)
#[derive(Debug)]
pub struct RCluster {
    pub abs_nr: i32,
    pub article: Vec<u8>,
    pub primaries: Vec<Typ>,
    pub consequent: ClusterRec,
    pub cluster_type: Typ,
}

/// CClusterObj
#[derive(Debug)]
pub struct CCluster {
    pub abs_nr: i32,
    pub article: Vec<u8>,
    pub primaries: Vec<Typ>,
    pub antecedent: AttrCollection,
    pub consequent: ClusterRec,
    pub cluster_type: Typ,
}

/// FClusterObj
#[derive(Debug)]
pub struct FCluster {
    pub abs_nr: i32,
    pub article: Vec<u8>,
    pub primaries: Vec<Typ>,
    pub consequent: ClusterRec,
    pub cluster_term: Trm,
    pub cluster_type: Option<Typ>,
}

/// The part of StructConstrObj beyond ConstrObj
#[derive(Clone, Debug)]
pub struct StructPart {
    pub prefixes: Vec<Typ>,
    pub struct_mode_aggr_nr: i32,
    /// fFields (a NatSet: sorted, no duplicates)
    pub fields: Vec<i32>,
}

/// The part of AggrConstrObj beyond ConstrTypObj
#[derive(Clone, Debug)]
pub struct AggrPart {
    pub aggreg_base: i32,
    /// fAggrColl (the IntKeys of its PIntItems, in order)
    pub aggr_coll: Vec<i32>,
}

/// ConstrObj, ConstrTypObj (constr_typ), StructConstrObj (structure),
/// AggrConstrObj (constr_typ and aggregate). fStructLoci is always empty
/// and is not kept.
#[derive(Clone, Debug)]
pub struct Constr {
    pub kind: ConstructorsKind,
    pub article: Vec<u8>,
    pub abs_nr: i32,
    pub primaries: Vec<Typ>,
    pub which_constr_nr: i32,
    pub superfluous: u8,
    pub properties: PropertySet,
    pub first_arg: i32,
    pub second_arg: i32,
    /// fConstrTyp of ConstrTypObj (nil until set)
    pub constr_typ: Option<Typ>,
    pub structure: Option<StructPart>,
    pub aggregate: Option<AggrPart>,
}

impl Constr {
    /// ConstrObj.Init (InitInternal), with the parts of the descendant
    /// that `kind` gives (ConstrTypObj.Init: fConstrTyp nil;
    /// StructConstrObj.Init: no prefixes, no fields, fStructModeAggrNr 0;
    /// AggrConstrObj.Init: fAggregBase 0, no fields).
    pub fn new(kind: ConstructorsKind, abs_nr: i32, article: Vec<u8>) -> Constr {
        Constr {
            kind,
            article,
            abs_nr,
            primaries: Vec::new(),
            which_constr_nr: 0,
            superfluous: 0,
            properties: 0,
            first_arg: 0,
            second_arg: 0,
            constr_typ: None,
            structure: (kind == ConstructorsKind::StructMode).then(|| StructPart {
                prefixes: Vec::new(),
                struct_mode_aggr_nr: 0,
                fields: Vec::new(),
            }),
            aggregate: (kind == ConstructorsKind::Aggregate).then(|| AggrPart {
                aggreg_base: 0,
                aggr_coll: Vec::new(),
            }),
        }
    }

    pub fn has_property(&self, p: PropertyKind) -> bool {
        self.properties & prop_bit(p) != 0
    }

    /// fConstrTyp of a ConstrTypObj (nil dereference otherwise)
    pub fn typ(&self) -> &Typ {
        self.constr_typ
            .as_ref()
            .expect("fConstrTyp of a constructor without type")
    }
}

/// The global tables the procedures below read: Constr (per kind) and
/// gBuiltIn.
#[derive(Debug)]
pub struct Tables {
    pub constr: [Vec<Constr>; 7],
    pub builtin: [i32; REQUIREMENT_COUNT],
    /// InferConstDef (correl): the inference constants of the checker
    /// stage, which EqTrm, EsTrm and CopyTrmType read
    pub infer_const_def: InferConstDefList,
}

impl Tables {
    /// Constr\[c].At(nr) (also used for Constr\[c].Items^\[nr], which has no
    /// range check in Pascal)
    pub fn at(&self, c: ConstructorsKind, nr: i32) -> &Constr {
        usize::try_from(nr)
            .ok()
            .and_then(|i| self.constr[c.index()].get(i))
            .unwrap_or_else(|| panic!("Constr[{c:?}] index {nr} out of range"))
    }

    pub fn rq(&self, r: usize) -> i32 {
        self.builtin[r]
    }
}

/// LociSubstitution (gSubstTrm), indexed 1..2*MaxArgNbr. The terms are
/// shared (Rc), since CheckLociTypes compares them by pointer.
/// A fixed array, not a Vec: the checker copies the substitution for every
/// backtracking point, and a copy then needs no allocation.
pub type Subst = [Option<Rc<Trm>>; 2 * MAX_ARG_NBR + 1];

pub fn empty_subst() -> Subst {
    std::array::from_fn(|_| None)
}

/// The set of the places of `s` that hold a term, as bits
fn filled_places(s: &Subst) -> u32 {
    s.iter()
        .enumerate()
        .fold(0, |m, (k, t)| if t.is_some() { m | 1 << k } else { m })
}

/// `*s = empty_subst()`
pub fn reset_subst(s: &mut Subst) {
    // Not in Pascal: most resets find the substitution empty. One OR of
    // the pointers, without branches, is cheaper than a drop of each place.
    let any = (s.iter()).fold(0usize, |m, t| {
        m | t.as_ref().map_or(0, |r| Rc::as_ptr(r) as usize)
    });
    if any != 0 {
        s.fill(None);
    }
}

/// TTPairObj of gTermCollection. nTyp is changed while the pair is in
/// the collection (see InsertTermInTTColl), hence the RefCell.
#[derive(Debug)]
pub struct TTPair {
    /// nTermScope
    pub term_scope: i32,
    pub trm: Trm,
    /// SizeOfTrm(trm), the first key of the ordering (kept, not recounted
    /// in every comparison of a search)
    pub size: i32,
    pub typ: RefCell<Typ>,
}

// ---------------------------------------------------------------------
// Construction

/// NewVarTrm
pub fn new_var_trm(sort: u8, nr: i32) -> Trm {
    Trm {
        sort,
        patt_nr: 0,
        kind: TrmKind::Var { nr },
    }
}

/// NewFuncTrm: functor 0 gives an incorrect term
pub fn new_func_trm(nr: i32, args: TrmList) -> Trm {
    if nr == 0 {
        return new_incor_trm();
    }
    new_loc_func_trm(IK_TRM_FUNCTOR, nr, args)
}

/// NewLocFuncTrm
pub fn new_loc_func_trm(sort: u8, nr: i32, args: TrmList) -> Trm {
    Trm {
        sort,
        patt_nr: 0,
        kind: TrmKind::Func { nr, args },
    }
}

/// NewPrivFuncTrm
pub fn new_priv_func_trm(nr: i32, args: TrmList, exp: Trm) -> Trm {
    Trm {
        sort: IK_TRM_PRIV_FUNC,
        patt_nr: 0,
        kind: TrmKind::PrivFunc {
            nr,
            args,
            exp: Box::new(exp),
        },
    }
}

/// NewFraenkelTrm (the identifiers are 0)
pub fn new_fraenkel_trm(scope: Trm, compr: Frm, lambda_args: Vec<Typ>) -> Trm {
    let idents = vec![0; lambda_args.len()];
    new_fraenkel_trm_i(scope, compr, lambda_args, idents)
}

/// NewFraenkelTrmI
pub fn new_fraenkel_trm_i(scope: Trm, compr: Frm, lambda_args: Vec<Typ>, idents: Vec<i32>) -> Trm {
    assert!(
        idents.len() == lambda_args.len(),
        "MizAssert 2583 (errBadTypeIds)"
    );
    Trm {
        sort: IK_TRM_FRAENKEL,
        patt_nr: 0,
        kind: TrmKind::Fraenkel {
            lambda_args,
            scope: Box::new(scope),
            compr: Box::new(compr),
            idents,
        },
    }
}

/// NewChoiceTrm
pub fn new_choice_trm(typ: Typ) -> Trm {
    Trm {
        sort: IK_TRM_CHOICE,
        patt_nr: 0,
        kind: TrmKind::Choice { typ: Box::new(typ) },
    }
}

/// NewQuaTrm
pub fn new_qua_trm(trm: Trm, typ: Typ) -> Trm {
    Trm {
        sort: IK_TRM_QUA,
        patt_nr: 0,
        kind: TrmKind::Qua {
            trm: Box::new(trm),
            typ: Box::new(typ),
        },
    }
}

/// NewItTrm
pub fn new_it_trm() -> Trm {
    Trm {
        sort: IK_TRM_IT,
        patt_nr: 0,
        kind: TrmKind::Uniq,
    }
}

/// NewInCorTrm
pub fn new_incor_trm() -> Trm {
    Trm {
        sort: IK_ERROR,
        patt_nr: 0,
        kind: TrmKind::Uniq,
    }
}

/// TypObj.Init
pub fn new_typ(
    sort: u8,
    lower: AttrCollection,
    upper: AttrCollection,
    mod_nr: i32,
    args: TrmList,
) -> Typ {
    Typ {
        sort,
        patt_nr: 0,
        lower,
        upper,
        mod_nr,
        args,
    }
}

/// NewStandardTyp: mode 0 gives an incorrect type
pub fn new_standard_typ(
    sort: u8,
    lower: AttrCollection,
    upper: AttrCollection,
    mod_nr: i32,
    args: TrmList,
) -> Typ {
    if mod_nr != 0 {
        new_typ(sort, lower, upper, mod_nr, args)
    } else {
        new_incor_typ()
    }
}

/// NewInCorTyp
pub fn new_incor_typ() -> Typ {
    new_typ(
        IK_ERROR,
        AttrCollection::new(),
        AttrCollection::new(),
        0,
        Vec::new(),
    )
}

fn new_frm(sort: u8, kind: FrmKind) -> Frm {
    Frm {
        sort,
        patt_nr: 0,
        kind,
    }
}

/// NewVerum
pub fn new_verum() -> Frm {
    new_frm(IK_FRM_VERUM, FrmKind::Uniq)
}

/// NewInCorFrm
pub fn new_incor_frm() -> Frm {
    new_frm(IK_ERROR, FrmKind::Uniq)
}

/// NewNegDis: removes a double negation; an error stays an error
pub fn new_neg_dis(arg: Frm) -> Frm {
    match arg.sort {
        IK_FRM_NEG => match arg.kind {
            FrmKind::Neg { arg } => *arg,
            _ => unreachable!(),
        },
        IK_ERROR => arg,
        _ => new_frm(IK_FRM_NEG, FrmKind::Neg { arg: Box::new(arg) }),
    }
}

/// ConjFrmObj.Init
pub fn new_conj_frm_obj(conjuncts: Vec<Frm>) -> Frm {
    new_frm(IK_FRM_CONJ, FrmKind::Conj { conjuncts })
}

/// NewUniv
pub fn new_univ(typ: Typ, scope: Frm) -> Frm {
    if typ.sort == IK_ERROR || scope.sort == IK_ERROR {
        return new_incor_frm();
    }
    new_frm(
        IK_FRM_UNIV,
        FrmKind::Univ {
            var_id: 0,
            typ: Box::new(typ),
            scope: Box::new(scope),
        },
    )
}

/// NewPredFrm
pub fn new_pred_frm(sort: u8, nr: i32, args: TrmList, patt_nr: i32) -> Frm {
    Frm {
        sort,
        patt_nr,
        kind: FrmKind::Pred { nr, args },
    }
}

/// NewLocPredFrm
pub fn new_loc_pred_frm(nr: i32, args: TrmList, exp: Frm) -> Frm {
    new_frm(
        IK_FRM_PRIV_PRED,
        FrmKind::LocPred {
            nr,
            args,
            exp: Box::new(exp),
        },
    )
}

/// NewQualFrm
pub fn new_qual_frm(trm: Trm, typ: Typ) -> Frm {
    if typ.sort == IK_ERROR || trm.sort == IK_ERROR {
        return new_incor_frm();
    }
    new_frm(
        IK_FRM_QUAL,
        FrmKind::Qual {
            trm: Box::new(trm),
            typ: Box::new(typ),
        },
    )
}

/// NewFlexFrm (FrmSort ikFrmFlexConj)
pub fn new_flex_frm(
    left_orig: Frm,
    right_orig: Frm,
    expansion: Frm,
    left_trm: Trm,
    right_trm: Trm,
) -> Frm {
    new_frm(
        IK_FRM_FLEX_CONJ,
        FrmKind::Flex {
            left_orig: Box::new(left_orig),
            right_orig: Box::new(right_orig),
            left_trm: Box::new(left_trm),
            right_trm: Box::new(right_trm),
            expansion: Box::new(expansion),
        },
    )
}

/// SwapArguments: a copy of the list with the arguments at the
/// positions fFirst and fSecond (1-based, words) swapped.
fn swap_arguments(list: &TrmList, first: i32, second: i32) -> TrmList {
    let mut res = list.clone();
    let (mut f, mut s) = (first as u16 as usize, second as u16 as usize);
    if f > s {
        std::mem::swap(&mut f, &mut s);
    }
    // lList1 is the f-th element (nil dereference if there is none),
    // lList2 the s-th after it (MizAssert 2578)
    assert!(f >= 1 && f <= res.len(), "SwapArguments: nil dereference");
    assert!(s > f && s <= res.len(), "MizAssert 2578");
    res.swap(f - 1, s - 1);
    res
}

// ---------------------------------------------------------------------
// Copying (CopyTerm, CopyType, CopyFormula, CopyCluster) with the
// instantiation of loci (Instantiated, Instantiation, BoundBase)

/// The global state CopyTerm uses: BoundVarNbr (changed and restored
/// while copying Fraenkel terms and universal formulas) and, when
/// Instantiated, Instantiation[1..MaxInstTrmNbr] and BoundBase.
pub struct CopyCtx<'a> {
    pub bound_var_nbr: i32,
    inst: Option<(&'a [Option<&'a Trm>], i32)>,
}

impl<'a> CopyCtx<'a> {
    /// Instantiated = false
    pub fn plain(bound_var_nbr: i32) -> CopyCtx<'a> {
        CopyCtx {
            bound_var_nbr,
            inst: None,
        }
    }

    /// Instantiated = true with Instantiation = `inst` (index 0 unused)
    /// and BoundBase = BoundVarNbr
    pub fn inst(inst: &'a [Option<&'a Trm>], bound_var_nbr: i32) -> CopyCtx<'a> {
        CopyCtx {
            bound_var_nbr,
            inst: Some((inst, bound_var_nbr)),
        }
    }
}

/// The Instantiation that InstTyp, InstCluster set from a term list:
/// Instantiation\[k] is the k-th term. (The entries after the list keep
/// older values in Pascal; here they are nil: see PORTING_NOTES.md.)
pub fn inst_of_list(list: &TrmList) -> [Option<&Trm>; MAX_INST_TRM_NBR + 1] {
    assert!(
        list.len() <= MAX_INST_TRM_NBR,
        "Instantiation overflow (no range check in Pascal)"
    );
    let mut v = [None; MAX_INST_TRM_NBR + 1];
    for (k, t) in list.iter().enumerate() {
        v[k + 1] = Some(t);
    }
    v
}

/// The Instantiation that InitInst sets from gSubstTrm
pub fn inst_of_subst(subst: &Subst) -> [Option<&Trm>; MAX_INST_TRM_NBR + 1] {
    let mut v = [None; MAX_INST_TRM_NBR + 1];
    for k in 1..=2 * MAX_ARG_NBR {
        v[k] = subst[k].as_deref();
    }
    v
}

/// CopyTerm
pub fn copy_term(t: &Trm, ctx: &mut CopyCtx) -> Trm {
    if t.sort == IK_TRM_EQ_CONST {
        return t.clone();
    }
    if let Some((inst, bound_base)) = ctx.inst {
        if t.sort == IK_TRM_LOCUS {
            let nr = t.var_nr();
            let src = usize::try_from(nr)
                .ok()
                .and_then(|i| inst.get(i).copied().flatten())
                .unwrap_or_else(|| panic!("CopyTerm: Instantiation[{nr}] is nil"));
            let mut sub = CopyCtx::plain(ctx.bound_var_nbr);
            let mut res = copy_term(src, &mut sub);
            ren_bound_trm(&mut res, bound_base, ctx.bound_var_nbr - bound_base);
            return res;
        }
    }
    let mut res = match &t.kind {
        TrmKind::Func { nr, args }
            if matches!(
                t.sort,
                IK_TRM_SCH_FUNC | IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG
            ) =>
        {
            new_loc_func_trm(t.sort, *nr, copy_term_list(args, ctx))
        }
        TrmKind::PrivFunc { nr, args, exp } if t.sort == IK_TRM_PRIV_FUNC => {
            let a = copy_term_list(args, ctx);
            new_priv_func_trm(*nr, a, copy_term(exp, ctx))
        }
        TrmKind::Fraenkel {
            lambda_args,
            scope,
            compr,
            idents,
        } if t.sort == IK_TRM_FRAENKEL => {
            let i = ctx.bound_var_nbr;
            let mut args = Vec::with_capacity(lambda_args.len());
            for a in lambda_args {
                ctx.bound_var_nbr += 1;
                args.push(copy_typ(a, ctx));
            }
            let s = copy_term(scope, ctx);
            let c = copy_frm(compr, ctx);
            let r = new_fraenkel_trm_i(s, c, args, idents.clone());
            ctx.bound_var_nbr = i;
            r
        }
        TrmKind::Choice { typ } if t.sort == IK_TRM_CHOICE => new_choice_trm(copy_typ(typ, ctx)),
        TrmKind::Qua { trm, typ } if t.sort == IK_TRM_QUA => {
            let a = copy_term(trm, ctx);
            new_qua_trm(a, copy_typ(typ, ctx))
        }
        TrmKind::Var { nr }
            if matches!(
                t.sort,
                IK_TRM_LOCUS
                    | IK_TRM_BOUND
                    | IK_TRM_CONSTANT
                    | IK_TRM_INF_CONST
                    | IK_TRM_NUMERAL
                    | IK_TRM_FREE_VAR
                    | IK_TRM_LAMBDA_VAR
            ) =>
        {
            new_var_trm(t.sort, *nr)
        }
        _ if t.sort == IK_TRM_IT => new_it_trm(),
        _ if t.sort == IK_ERROR => new_incor_trm(),
        _ => panic!("RunTimeError 2044: CopyTerm of sort {}", t.sort),
    };
    res.patt_nr = t.patt_nr;
    res
}

/// CopyTermList
pub fn copy_term_list(l: &TrmList, ctx: &mut CopyCtx) -> TrmList {
    l.iter().map(|t| copy_term(t, ctx)).collect()
}

/// AttrObj.CopyAttribute
pub fn copy_attr(a: &Attr, ctx: &mut CopyCtx) -> Attr {
    Attr {
        nr: a.nr,
        neg: a.neg,
        args: copy_term_list(&a.args, ctx),
        patt_nr: a.patt_nr,
    }
}

/// CopyCluster (MAttrCollection.CopyAll: the items in order, fConsistent
/// kept)
pub fn copy_cluster(c: &AttrCollection, ctx: &mut CopyCtx) -> AttrCollection {
    AttrCollection {
        items: c.items.iter().map(|a| copy_attr(a, ctx)).collect(),
        consistent: c.consistent,
    }
}

/// TypObj.CopyType
pub fn copy_typ(t: &Typ, ctx: &mut CopyCtx) -> Typ {
    let lower = copy_cluster(&t.lower, ctx);
    let upper = copy_cluster(&t.upper, ctx);
    Typ {
        sort: t.sort,
        patt_nr: t.patt_nr,
        lower,
        upper,
        mod_nr: t.mod_nr,
        args: copy_term_list(&t.args, ctx),
    }
}

/// FrmObj.CopyFormula (the virtual methods of the descendants)
pub fn copy_frm(f: &Frm, ctx: &mut CopyCtx) -> Frm {
    match &f.kind {
        FrmKind::Qual { trm, typ } => {
            let t = copy_term(trm, ctx);
            Frm {
                sort: IK_FRM_QUAL,
                patt_nr: f.patt_nr,
                kind: FrmKind::Qual {
                    trm: Box::new(t),
                    typ: Box::new(copy_typ(typ, ctx)),
                },
            }
        }
        FrmKind::Univ { var_id, typ, scope } => {
            ctx.bound_var_nbr += 1;
            let q = copy_typ(typ, ctx);
            let s = copy_frm(scope, ctx);
            ctx.bound_var_nbr -= 1;
            Frm {
                sort: IK_FRM_UNIV,
                patt_nr: f.patt_nr,
                kind: FrmKind::Univ {
                    var_id: *var_id,
                    typ: Box::new(q),
                    scope: Box::new(s),
                },
            }
        }
        FrmKind::Conj { conjuncts } => Frm {
            sort: IK_FRM_CONJ,
            patt_nr: f.patt_nr,
            kind: FrmKind::Conj {
                conjuncts: conjuncts.iter().map(|c| copy_frm(c, ctx)).collect(),
            },
        },
        FrmKind::Bin { left, right } => {
            let l = copy_frm(left, ctx);
            Frm {
                sort: f.sort,
                patt_nr: 0,
                kind: FrmKind::Bin {
                    left: Box::new(l),
                    right: Box::new(copy_frm(right, ctx)),
                },
            }
        }
        FrmKind::Neg { arg } => Frm {
            sort: IK_FRM_NEG,
            patt_nr: f.patt_nr,
            kind: FrmKind::Neg {
                arg: Box::new(copy_frm(arg, ctx)),
            },
        },
        FrmKind::Pred { nr, args } => Frm {
            sort: f.sort,
            patt_nr: f.patt_nr,
            kind: FrmKind::Pred {
                nr: *nr,
                args: copy_term_list(args, ctx),
            },
        },
        FrmKind::LocPred { nr, args, exp } => {
            let a = copy_term_list(args, ctx);
            Frm {
                sort: IK_FRM_PRIV_PRED,
                patt_nr: f.patt_nr,
                kind: FrmKind::LocPred {
                    nr: *nr,
                    args: a,
                    exp: Box::new(copy_frm(exp, ctx)),
                },
            }
        }
        FrmKind::Uniq => Frm {
            sort: f.sort,
            patt_nr: f.patt_nr,
            kind: FrmKind::Uniq,
        },
        // FlexFrmObj.CopyFormula: InitD, which sets no nPattNr
        FrmKind::Flex {
            left_orig,
            right_orig,
            left_trm,
            right_trm,
            expansion,
        } => {
            let lo = copy_frm(left_orig, ctx);
            let ro = copy_frm(right_orig, ctx);
            let ex = copy_frm(expansion, ctx);
            let lt = copy_term(left_trm, ctx);
            let rt = copy_term(right_trm, ctx);
            new_flex_frm(lo, ro, ex, lt, rt)
        }
    }
}

/// InstCluster
pub fn inst_cluster(c: &AttrCollection, list: &TrmList, bound_var_nbr: i32) -> AttrCollection {
    let inst = inst_of_list(list);
    copy_cluster(c, &mut CopyCtx::inst(&inst, bound_var_nbr))
}

/// TypObj.InstTyp
pub fn inst_typ(t: &Typ, list: &TrmList, bound_var_nbr: i32) -> Typ {
    let inst = inst_of_list(list);
    copy_typ(t, &mut CopyCtx::inst(&inst, bound_var_nbr))
}

/// WithinTerm(fTrm, RenBound) (IncBounVarNbr is false, so the shift
/// BoundVarNbr-BoundBase is constant): bound variables above BoundBase
/// are shifted.
fn ren_bound_trm(t: &mut Trm, bound_base: i32, shift: i32) {
    let sort = t.sort;
    match &mut t.kind {
        TrmKind::Var { nr } => {
            if matches!(
                sort,
                IK_TRM_LOCUS
                    | IK_TRM_BOUND
                    | IK_TRM_CONSTANT
                    | IK_TRM_INF_CONST
                    | IK_TRM_EQ_CONST
                    | IK_TRM_FREE_VAR
                    | IK_TRM_LAMBDA_VAR
            ) {
                if sort == IK_TRM_BOUND && *nr > bound_base {
                    *nr += shift;
                }
            } else if sort != IK_TRM_NUMERAL {
                panic!("RunTimeError 2053: WithinTrm of sort {sort}");
            }
        }
        TrmKind::Uniq => {
            if sort != IK_TRM_IT && sort != IK_ERROR {
                panic!("RunTimeError 2053: WithinTrm of sort {sort}");
            }
        }
        TrmKind::EqConst(_) => {}
        TrmKind::Func { args, .. } => ren_bound_list(args, bound_base, shift),
        TrmKind::PrivFunc { args, exp, .. } => {
            ren_bound_list(args, bound_base, shift);
            ren_bound_trm(exp, bound_base, shift);
        }
        TrmKind::Fraenkel {
            lambda_args,
            scope,
            compr,
            ..
        } => {
            for a in lambda_args {
                ren_bound_typ(a, bound_base, shift);
            }
            ren_bound_trm(scope, bound_base, shift);
            ren_bound_frm(compr, bound_base, shift);
        }
        TrmKind::Choice { typ } => ren_bound_typ(typ, bound_base, shift),
        TrmKind::Qua { .. } => panic!("RunTimeError 2053: WithinTrm of a qua term"),
    }
}

/// WithinTrmList: a list of MaxElemNbr or more terms is the run-time
/// error 2018 (also when it has exactly MaxElemNbr terms).
fn ren_bound_list(l: &mut TrmList, bound_base: i32, shift: i32) {
    for t in l.iter_mut().take(MAX_ELEM_NBR) {
        ren_bound_trm(t, bound_base, shift);
    }
    if l.len() >= MAX_ELEM_NBR {
        panic!("RunTimeError 2018: WithinTrmList of {} terms", l.len());
    }
}

fn ren_bound_cluster(c: &mut AttrCollection, bound_base: i32, shift: i32) {
    for a in &mut c.items {
        ren_bound_list(&mut a.args, bound_base, shift);
    }
}

fn ren_bound_typ(t: &mut Typ, bound_base: i32, shift: i32) {
    ren_bound_cluster(&mut t.lower, bound_base, shift);
    ren_bound_cluster(&mut t.upper, bound_base, shift);
    if t.sort == IK_TYP_MODE || t.sort == IK_TYP_STRUCT {
        ren_bound_list(&mut t.args, bound_base, shift);
    }
}

fn ren_bound_frm(f: &mut Frm, bound_base: i32, shift: i32) {
    match &mut f.kind {
        FrmKind::Qual { trm, typ } => {
            ren_bound_trm(trm, bound_base, shift);
            ren_bound_typ(typ, bound_base, shift);
        }
        FrmKind::Univ { typ, scope, .. } => {
            ren_bound_typ(typ, bound_base, shift);
            ren_bound_frm(scope, bound_base, shift);
        }
        FrmKind::Conj { conjuncts } => {
            for c in conjuncts {
                ren_bound_frm(c, bound_base, shift);
            }
        }
        FrmKind::Bin { left, right } => {
            ren_bound_frm(left, bound_base, shift);
            ren_bound_frm(right, bound_base, shift);
        }
        FrmKind::Neg { arg } => ren_bound_frm(arg, bound_base, shift),
        FrmKind::Pred { args, .. } => ren_bound_list(args, bound_base, shift),
        FrmKind::LocPred { args, exp, .. } => {
            ren_bound_list(args, bound_base, shift);
            ren_bound_frm(exp, bound_base, shift);
        }
        FrmKind::Uniq => {}
        FrmKind::Flex {
            left_orig,
            right_orig,
            left_trm,
            right_trm,
            expansion,
        } => {
            ren_bound_frm(left_orig, bound_base, shift);
            ren_bound_frm(right_orig, bound_base, shift);
            ren_bound_frm(expansion, bound_base, shift);
            ren_bound_trm(left_trm, bound_base, shift);
            ren_bound_trm(right_trm, bound_base, shift);
        }
    }
}

// ---------------------------------------------------------------------
// Adjusting to the redefined constructors

fn skip_superfluous(args: &[Trm], n: u8) -> &[Trm] {
    assert!(
        n as usize <= args.len(),
        "nil dereference skipping the superfluous arguments"
    );
    &args[n as usize..]
}

impl Tables {
    /// OriginalNr
    pub fn original_nr(&self, c: ConstructorsKind, nr: i32) -> i32 {
        self.at(c, nr).which_constr_nr
    }

    /// AttrObj.AdjustAttr
    pub fn adjust_attr<'a>(&self, a: &'a Attr) -> (i32, &'a [Trm]) {
        self.adjust_attr_parts(a.nr, &a.args)
    }

    /// AttrObj.AdjustAttr of an attribute given by its number and arguments
    pub fn adjust_attr_parts<'a>(&self, nr: i32, args: &'a [Trm]) -> (i32, &'a [Trm]) {
        let c = self.at(ConstructorsKind::Attribute, nr);
        if c.which_constr_nr != 0 {
            (c.which_constr_nr, skip_superfluous(args, c.superfluous))
        } else {
            (nr, args)
        }
    }

    /// AttrObj.AdjustedAttrNr
    pub fn adjusted_attr_nr(&self, a: &Attr) -> i32 {
        let c = self.at(ConstructorsKind::Attribute, a.nr);
        if c.which_constr_nr != 0 {
            c.which_constr_nr
        } else {
            a.nr
        }
    }

    /// AdjustTrm
    pub fn adjust_trm<'a>(&self, t: &'a Trm) -> (i32, &'a [Trm]) {
        let (nr, args) = t.func();
        let c = self.at(ConstructorsKind::Functor, nr);
        if c.which_constr_nr != 0 {
            (c.which_constr_nr, skip_superfluous(args, c.superfluous))
        } else {
            (nr, args)
        }
    }

    /// TypObj.AdjustTyp
    pub fn adjust_typ<'a>(&self, t: &'a Typ) -> (i32, &'a [Trm]) {
        assert!(
            t.sort == IK_TYP_STRUCT || t.sort == IK_TYP_MODE,
            "MizAssert 2148"
        );
        if t.sort == IK_TYP_STRUCT {
            return (t.mod_nr, &t.args);
        }
        let c = self.at(ConstructorsKind::Mode, t.mod_nr);
        if c.which_constr_nr != 0 {
            (c.which_constr_nr, skip_superfluous(&t.args, c.superfluous))
        } else {
            (t.mod_nr, &t.args)
        }
    }

    /// AdjustFrm and AdjustAttrFrm
    fn adjust_pred_frm<'a>(&self, c: ConstructorsKind, f: &'a Frm) -> (i32, &'a [Trm]) {
        let (nr, args) = f.pred();
        let k = self.at(c, nr);
        if k.which_constr_nr != 0 {
            (k.which_constr_nr, skip_superfluous(args, k.superfluous))
        } else {
            (nr, args)
        }
    }

    /// FuncRedefNr
    fn func_redef_nr(&self, nr: i32) -> i32 {
        let c = self.at(ConstructorsKind::Functor, nr);
        if c.which_constr_nr != 0 {
            c.which_constr_nr
        } else {
            nr
        }
    }

    /// CmpFuncTrm: a functor is greater than any other term, the other
    /// terms are equal, functors compare by FuncRedefNr.
    pub fn cmp_func_trm(&self, t1: &Trm, t2: &Trm) -> i32 {
        if t1.sort != IK_TRM_FUNCTOR {
            if t2.sort != IK_TRM_FUNCTOR {
                0
            } else {
                -1
            }
        } else if t2.sort != IK_TRM_FUNCTOR {
            1
        } else {
            compare_int(
                self.func_redef_nr(t1.func().0),
                self.func_redef_nr(t2.func().0),
            )
        }
    }
}

pub fn compare_int(a: i32, b: i32) -> i32 {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// SkipLocPred
pub fn skip_loc_pred(mut a: &Frm) -> &Frm {
    loop {
        while a.sort == IK_FRM_PRIV_PRED {
            if a.pred_exp().sort == IK_ERROR {
                return a;
            }
            a = a.pred_exp();
        }
        if a.sort == IK_FRM_NEG && a.neg_arg().sort == IK_FRM_PRIV_PRED {
            let mut l = a.neg_arg().pred_exp();
            if l.sort == IK_ERROR {
                return a;
            }
            while l.sort == IK_FRM_PRIV_PRED {
                l = l.pred_exp();
            }
            if l.sort == IK_ERROR {
                return a;
            }
            if l.sort == IK_FRM_NEG {
                a = l.neg_arg();
            }
        }
        if a.sort != IK_FRM_PRIV_PRED {
            return a;
        }
    }
}

// ---------------------------------------------------------------------
// The ordering of the term collection (CompareTrms and the others)

/// CompareTrmLists: the lists are assumed to have the same length (a
/// shorter second list is a nil dereference)
fn compare_trm_lists(tabs: &Tables, l1: &[Trm], l2: &[Trm]) -> i32 {
    for (k, t) in l1.iter().enumerate() {
        let t2 = l2.get(k).expect("CompareTrmLists: nil dereference");
        let c = compare_trms(tabs, t, t2);
        if c != 0 {
            return c;
        }
    }
    0
}

/// CompareAttr
fn compare_attr(tabs: &Tables, a1: &Attr, a2: &Attr) -> i32 {
    let (n1, l1) = tabs.adjust_attr(a1);
    let (n2, l2) = tabs.adjust_attr(a2);
    let c = compare_int(n1, n2);
    if c != 0 {
        return c;
    }
    let c = compare_int(a1.neg as i32, a2.neg as i32);
    if c != 0 {
        return c;
    }
    compare_trm_lists(tabs, l1, l2)
}

/// CompareClusters
fn compare_clusters(tabs: &Tables, c1: &AttrCollection, c2: &AttrCollection) -> i32 {
    let c = compare_int(c1.items.len() as i32, c2.items.len() as i32);
    if c != 0 {
        return c;
    }
    for (a1, a2) in c1.items.iter().zip(&c2.items) {
        let c = compare_attr(tabs, a1, a2);
        if c != 0 {
            return c;
        }
    }
    0
}

/// CompareTyps
fn compare_typs(tabs: &Tables, t1: &Typ, t2: &Typ) -> i32 {
    let c = compare_int(t1.sort as i32, t2.sort as i32);
    if c != 0 {
        return c;
    }
    let c = compare_int(t1.mod_nr, t2.mod_nr);
    if c != 0 {
        return c;
    }
    let c = compare_clusters(tabs, &t1.lower, &t2.lower);
    if c != 0 {
        return c;
    }
    compare_trm_lists(tabs, &t1.args, &t2.args)
}

/// CompareTypColls
fn compare_typ_colls(tabs: &Tables, c1: &[Typ], c2: &[Typ]) -> i32 {
    let c = compare_int(c1.len() as i32, c2.len() as i32);
    if c != 0 {
        return c;
    }
    for (t1, t2) in c1.iter().zip(c2) {
        let c = compare_typs(tabs, t1, t2);
        if c != 0 {
            return c;
        }
    }
    0
}

/// CompareFrms: SkipLocPred of the first formula only
fn compare_frms(tabs: &Tables, f1: &Frm, f2: &Frm) -> i32 {
    let f1 = skip_loc_pred(f1);
    let c = compare_int(f1.sort as i32, f2.sort as i32);
    if c != 0 {
        return c;
    }
    match f1.sort {
        IK_FRM_VERUM | IK_FRM_THESIS | IK_ERROR => 0,
        IK_FRM_NEG => compare_frms(tabs, f1.neg_arg(), f2.neg_arg()),
        IK_FRM_QUAL => {
            let (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("CompareFrms: bad qualifying formula")
            };
            let c = compare_trms(tabs, t1, t2);
            if c != 0 {
                return c;
            }
            compare_typs(tabs, y1, y2)
        }
        IK_FRM_CONJ => {
            let (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("CompareFrms: bad conjunction")
            };
            let c = compare_int(c1.len() as i32, c2.len() as i32);
            if c != 0 {
                return c;
            }
            for (a, b) in c1.iter().zip(c2) {
                let c = compare_frms(tabs, a, b);
                if c != 0 {
                    return c;
                }
            }
            0
        }
        IK_FRM_SCH_PRED | IK_FRM_ATTR | IK_FRM_PRIV_PRED | IK_FRM_PRED => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            let c = compare_int(n1, n2);
            if c != 0 {
                return c;
            }
            compare_trm_lists(tabs, a1, a2)
        }
        IK_FRM_UNIV => {
            let (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("CompareFrms: bad universal formula")
            };
            let c = compare_typs(tabs, y1, y2);
            if c != 0 {
                return c;
            }
            compare_frms(tabs, s1, s2)
        }
        s => panic!("RunTimeError 2049: CompareFrms of sort {s}"),
    }
}

/// SizeOfTrmList
fn size_of_trm_list(l: &[Trm]) -> i32 {
    l.iter().map(size_of_trm).sum()
}

/// SizeOfTyp
fn size_of_typ(t: &Typ) -> i32 {
    match t.sort {
        IK_TYP_MODE | IK_TYP_STRUCT => size_of_trm_list(&t.args) + 1,
        _ => 1,
    }
}

/// SizeOfTrm
fn size_of_trm(t: &Trm) -> i32 {
    match t.sort {
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
            size_of_trm_list(t.func().1) + 1
        }
        IK_TRM_PRIV_FUNC => size_of_trm(t.func_exp()),
        IK_TRM_CHOICE => match &t.kind {
            TrmKind::Choice { typ } => size_of_typ(typ),
            _ => unreachable!(),
        },
        IK_TRM_QUA => match &t.kind {
            TrmKind::Qua { trm, typ } => size_of_trm(trm) + size_of_typ(typ),
            _ => unreachable!(),
        },
        _ => 1,
    }
}

/// CompareTrms: the ordering of gTermCollection (by size first)
pub fn compare_trms(tabs: &Tables, t1: &Trm, t2: &Trm) -> i32 {
    compare_trms_sized(tabs, size_of_trm(t1), t1, size_of_trm(t2), t2)
}

/// CompareTrms with the sizes of the terms (SizeOfTrm) already known
fn compare_trms_sized(tabs: &Tables, size1: i32, t1: &Trm, size2: i32, t2: &Trm) -> i32 {
    let c = compare_int(size1, size2);
    if c != 0 {
        return c;
    }
    let t1 = skip_priv_func(t1);
    let t2 = skip_priv_func(t2);
    let c = compare_int(t1.sort as i32, t2.sort as i32);
    if c != 0 {
        return c;
    }
    match t1.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_FREE_VAR
        | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL | IK_TRM_EQ_CONST => {
            compare_int(t1.var_nr(), t2.var_nr())
        }
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
            let (n1, a1) = t1.func();
            let (n2, a2) = t2.func();
            let c = compare_int(n1, n2);
            if c != 0 {
                return c;
            }
            compare_trm_lists(tabs, a1, a2)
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
            let c = compare_trms(tabs, s1, s2);
            if c != 0 {
                return c;
            }
            let c = compare_frms(tabs, c1, c2);
            if c != 0 {
                return c;
            }
            compare_typ_colls(tabs, l1, l2)
        }
        IK_TRM_CHOICE => {
            let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) = (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            compare_typs(tabs, y1, y2)
        }
        IK_TRM_QUA => {
            let (TrmKind::Qua { trm: a1, typ: y1 }, TrmKind::Qua { trm: a2, typ: y2 }) =
                (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            let c = compare_trms(tabs, a1, a2);
            if c != 0 {
                return c;
            }
            compare_typs(tabs, y1, y2)
        }
        IK_TRM_IT => 0,
        s => panic!("RunTimeError 2341: CompareTrms of sort {s}"),
    }
}

// ---------------------------------------------------------------------
// The ordering of attribute collections (CompTrms and the others, with
// gStrictCompare = true, its value except within CompRdTrms)

/// CompTrmLists (same lengths assumed, as CompareTrmLists)
fn comp_trm_lists(tabs: &Tables, s: bool, l1: &[Trm], l2: &[Trm]) -> i32 {
    for (k, t) in l1.iter().enumerate() {
        let t2 = l2.get(k).expect("CompTrmLists: nil dereference");
        let c = comp_trms(tabs, s, t, t2);
        if c != 0 {
            return c;
        }
    }
    0
}

/// CompAbsAttr (with gStrictCompare = true)
pub fn comp_abs_attr(tabs: &Tables, a1: &Attr, a2: &Attr) -> i32 {
    comp_abs_attr_s(tabs, true, a1, a2)
}

/// CompRdTrms: CompTrms with gStrictCompare = false (private functors
/// are expanded, functors and predicates adjusted), the order of FrOper
/// and ChoiceTerm in the equalizer
pub fn comp_rd_trms(tabs: &Tables, t1: &Trm, t2: &Trm) -> i32 {
    comp_trms(tabs, false, t1, t2)
}

/// CompAbsAttr: the adjusted numbers, then the adjusted arguments; `s`
/// is gStrictCompare
fn comp_abs_attr_s(tabs: &Tables, s: bool, a1: &Attr, a2: &Attr) -> i32 {
    let (n1, l1) = tabs.adjust_attr(a1);
    let (n2, l2) = tabs.adjust_attr(a2);
    let c = compare_int(n1, n2);
    if c != 0 {
        return c;
    }
    comp_trm_lists(tabs, s, l1, l2)
}

/// CompAttr
fn comp_attr(tabs: &Tables, s: bool, a1: &Attr, a2: &Attr) -> i32 {
    let c = comp_abs_attr_s(tabs, s, a1, a2);
    if c != 0 {
        return c;
    }
    compare_int(a1.neg as i32, a2.neg as i32)
}

/// CompClusters
fn comp_clusters(tabs: &Tables, s: bool, c1: &AttrCollection, c2: &AttrCollection) -> i32 {
    let c = compare_int(c1.items.len() as i32, c2.items.len() as i32);
    if c != 0 {
        return c;
    }
    for (a1, a2) in c1.items.iter().zip(&c2.items) {
        let c = comp_attr(tabs, s, a1, a2);
        if c != 0 {
            return c;
        }
    }
    0
}

/// CompTyps
fn comp_typs(tabs: &Tables, s: bool, t1: &Typ, t2: &Typ) -> i32 {
    let c = compare_int(t1.sort as i32, t2.sort as i32);
    if c != 0 {
        return c;
    }
    let c = compare_int(t1.mod_nr, t2.mod_nr);
    if c != 0 {
        return c;
    }
    let c = comp_clusters(tabs, s, &t1.lower, &t2.lower);
    if c != 0 {
        return c;
    }
    comp_trm_lists(tabs, s, &t1.args, &t2.args)
}

/// CompTypColls
fn comp_typ_colls(tabs: &Tables, s: bool, c1: &[Typ], c2: &[Typ]) -> i32 {
    let c = compare_int(c1.len() as i32, c2.len() as i32);
    if c != 0 {
        return c;
    }
    for (t1, t2) in c1.iter().zip(c2) {
        let c = comp_typs(tabs, s, t1, t2);
        if c != 0 {
            return c;
        }
    }
    0
}

/// The first and the last formula and the expansion of a flex-conjunction
fn flex_frms(f: &Frm) -> (&Frm, &Frm, &Frm) {
    match &f.kind {
        FrmKind::Flex {
            left_orig,
            right_orig,
            expansion,
            ..
        } => (left_orig, right_orig, expansion),
        _ => panic!("not a flex-conjunction (sort {})", f.sort),
    }
}

/// CompFrms; `s` is gStrictCompare
fn comp_frms(tabs: &Tables, s: bool, f1: &Frm, f2: &Frm) -> i32 {
    let c = compare_int(f1.sort as i32, f2.sort as i32);
    if c != 0 {
        return c;
    }
    match f1.sort {
        IK_FRM_VERUM | IK_FRM_THESIS | IK_ERROR => 0,
        IK_FRM_NEG => comp_frms(tabs, s, f1.neg_arg(), f2.neg_arg()),
        IK_FRM_QUAL => {
            let (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("CompFrms: bad qualifying formula")
            };
            let c = comp_trms(tabs, s, t1, t2);
            if c != 0 {
                return c;
            }
            comp_typs(tabs, s, y1, y2)
        }
        IK_FRM_CONJ => {
            let (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("CompFrms: bad conjunction")
            };
            let c = compare_int(c1.len() as i32, c2.len() as i32);
            if c != 0 {
                return c;
            }
            for (a, b) in c1.iter().zip(c2) {
                let c = comp_frms(tabs, s, a, b);
                if c != 0 {
                    return c;
                }
            }
            0
        }
        IK_FRM_ATTR | IK_FRM_PRED if !s => {
            let ((n1, a1), (n2, a2)) = if f1.sort == IK_FRM_ATTR {
                (tabs.adjust_attr_frm(f1), tabs.adjust_attr_frm(f2))
            } else {
                (tabs.adjust_frm(f1), tabs.adjust_frm(f2))
            };
            let c = compare_int(n1, n2);
            if c != 0 {
                return c;
            }
            comp_trm_lists(tabs, s, a1, a2)
        }
        IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED | IK_FRM_ATTR | IK_FRM_PRED => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            let c = compare_int(n1, n2);
            if c != 0 {
                return c;
            }
            let c = comp_trm_lists(tabs, s, a1, a2);
            // PASCAL-ERROR 8 (PASCAL_ERRORS.md): the same number can be
            // that of another defpred, in a block that has ended
            match (c, &f1.kind, &f2.kind) {
                (0, FrmKind::LocPred { exp: e1, .. }, FrmKind::LocPred { exp: e2, .. }) => {
                    comp_frms(tabs, s, e1, e2)
                }
                _ => c,
            }
        }
        IK_FRM_FLEX_CONJ => {
            let (l1, r1, e1) = flex_frms(f1);
            let (l2, r2, e2) = flex_frms(f2);
            [(l1, l2), (r1, r2), (e1, e2)]
                .into_iter()
                .map(|(a, b)| comp_frms(tabs, s, a, b))
                .find(|&c| c != 0)
                .unwrap_or(0)
        }
        IK_FRM_UNIV => {
            let (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("CompFrms: bad universal formula")
            };
            let c = comp_typs(tabs, s, y1, y2);
            if c != 0 {
                return c;
            }
            comp_frms(tabs, s, s1, s2)
        }
        s => panic!("RunTimeError 2049: CompFrms of sort {s}"),
    }
}

/// CompTrms; `s` is gStrictCompare
fn comp_trms(tabs: &Tables, s: bool, mut t1: &Trm, mut t2: &Trm) -> i32 {
    if !s {
        while let TrmKind::PrivFunc { exp, .. } = &t1.kind {
            if exp.sort == IK_ERROR {
                break;
            }
            t1 = exp;
        }
        while let TrmKind::PrivFunc { exp, .. } = &t2.kind {
            if exp.sort == IK_ERROR {
                break;
            }
            t2 = exp;
        }
    }
    let c = compare_int(t1.sort as i32, t2.sort as i32);
    if c != 0 {
        return c;
    }
    match t1.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_FREE_VAR
        | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL | IK_TRM_EQ_CONST => {
            compare_int(t1.var_nr(), t2.var_nr())
        }
        IK_TRM_FUNCTOR if !s => {
            let (n1, a1) = tabs.adjust_trm(t1);
            let (n2, a2) = tabs.adjust_trm(t2);
            let c = compare_int(n1, n2);
            if c != 0 {
                return c;
            }
            comp_trm_lists(tabs, s, a1, a2)
        }
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR | IK_TRM_FUNCTOR => {
            let (n1, a1) = t1.func();
            let (n2, a2) = t2.func();
            let c = compare_int(n1, n2);
            if c != 0 {
                return c;
            }
            let c = comp_trm_lists(tabs, s, a1, a2);
            // PASCAL-ERROR 8, as in comp_frms
            match (c, &t1.kind, &t2.kind) {
                (0, TrmKind::PrivFunc { exp: e1, .. }, TrmKind::PrivFunc { exp: e2, .. }) => {
                    comp_trms(tabs, s, e1, e2)
                }
                _ => c,
            }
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
            let c = comp_typ_colls(tabs, s, l1, l2);
            if c != 0 {
                return c;
            }
            let c = comp_trms(tabs, s, s1, s2);
            if c != 0 {
                return c;
            }
            comp_frms(tabs, s, c1, c2)
        }
        IK_TRM_CHOICE => {
            let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) = (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            comp_typs(tabs, s, y1, y2)
        }
        IK_TRM_QUA => {
            let (TrmKind::Qua { trm: a1, typ: y1 }, TrmKind::Qua { trm: a2, typ: y2 }) =
                (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            let c = comp_trms(tabs, s, a1, a2);
            if c != 0 {
                return c;
            }
            comp_typs(tabs, s, y1, y2)
        }
        IK_TRM_IT | IK_ERROR => 0,
        s => panic!("RunTimeError 2351: CompTrms of sort {s}"),
    }
}

/// MSortedCollection.Search (Duplicates = false): `cmp(item)` is
/// Compare(KeyOf(item), Key). Gives whether found and the index (the
/// found one, or where to insert).
pub fn sorted_search<T>(items: &[T], mut cmp: impl FnMut(&T) -> i32) -> (bool, usize) {
    let mut found = false;
    let mut l: isize = 0;
    let mut h: isize = items.len() as isize - 1;
    while l <= h {
        let i = (l + h) >> 1;
        let c = cmp(&items[i as usize]);
        if c < 0 {
            l = i + 1;
        } else {
            h = i - 1;
            if c == 0 {
                found = true;
                l = i;
            }
        }
    }
    (found, l as usize)
}

// ---------------------------------------------------------------------
// MAttrCollection

impl AttrCollection {
    /// Init (consistent)
    pub fn new() -> AttrCollection {
        AttrCollection {
            items: Vec::new(),
            consistent: true,
        }
    }

    /// Refuted: Done (all the items freed) and fConsistent false
    fn refuted(&mut self) {
        self.items.clear();
        self.consistent = false;
    }

    fn search(&self, tabs: &Tables, key: &Attr) -> (bool, usize) {
        if self.items.is_empty() {
            return (false, 0);
        }
        let (nr, args) = tabs.adjust_attr(key);
        self.search_adjusted(tabs, nr, args)
    }

    /// Search with the adjusted number and arguments of the key
    pub(crate) fn search_adjusted(&self, tabs: &Tables, nr: i32, args: &[Trm]) -> (bool, usize) {
        sorted_search(&self.items, |a| {
            let (n, l) = tabs.adjust_attr(a);
            match compare_int(n, nr) {
                0 => comp_trm_lists(tabs, true, l, args),
                c => c,
            }
        })
    }

    /// Not in Pascal: the collection has an attribute equal (CompAbsAttr)
    /// to `a`, with its negation
    pub fn has_with_neg(&self, tabs: &Tables, a: &Attr) -> bool {
        let (found, i) = self.search(tabs, a);
        found && self.items[i].neg == a.neg
    }

    /// Insert: an attribute equal (CompAbsAttr) to one in the collection
    /// is dropped, and refutes the collection if its negation differs.
    pub fn insert(&mut self, tabs: &Tables, attr: Attr) {
        if !self.consistent {
            return;
        }
        let (found, i) = self.search(tabs, &attr);
        if found {
            if self.items[i].neg != attr.neg {
                self.refuted();
            }
            return;
        }
        self.items.insert(i, attr);
    }

    /// InsertAttr
    pub fn insert_attr(&mut self, tabs: &Tables, nr: i32, neg: u8, args: TrmList) {
        self.insert(
            tabs,
            Attr {
                nr,
                neg,
                args,
                patt_nr: 0,
            },
        );
    }

    /// EnlargeBy: the merge of the two sorted collections; the
    /// attributes taken from `another` are copied with `ctx` (under the
    /// instantiation when Instantiated). An attribute with the other
    /// negation refutes the collection.
    pub fn enlarge_by(&mut self, tabs: &Tables, another: &AttrCollection, ctx: &mut CopyCtx) {
        if !self.consistent {
            return;
        }
        if !another.consistent {
            self.refuted();
            return;
        }
        if another.items.is_empty() {
            return;
        }
        let old = std::mem::take(&mut self.items);
        let mut new = Vec::with_capacity(old.len() + another.items.len());
        let mut old_it = old.into_iter().peekable();
        let mut j = 0;
        // The copy of another.items[j] (CopyAttribute is repeated at each
        // step in Pascal, which gives the same copy)
        let mut copy_j: Option<Attr> = None;
        while let Some(oi) = old_it.peek() {
            let a = copy_j.get_or_insert_with(|| copy_attr(&another.items[j], ctx));
            match comp_abs_attr(tabs, oi, a) {
                -1 => {
                    new.push(old_it.next().unwrap());
                    continue;
                }
                0 => {
                    copy_j = None;
                    if another.items[j].neg != oi.neg {
                        self.refuted();
                        return;
                    }
                    new.push(old_it.next().unwrap());
                }
                _ => {
                    new.push(copy_j.take().unwrap());
                }
            }
            j += 1;
            if j >= another.items.len() {
                break;
            }
        }
        if old_it.peek().is_none() {
            for a in &another.items[j..] {
                new.push(copy_attr(a, ctx));
            }
        } else {
            new.extend(old_it);
        }
        self.items = new;
    }

    /// IsSubsetOf with an equality that does not use gSubstTrm (the
    /// saving and restoring of gSubstTrm is then void). `eq` gets
    /// (aClu^.Items^\[j], Items^\[i]).
    pub fn is_subset_of(
        &self,
        other: &AttrCollection,
        mut eq: impl FnMut(&Attr, &Attr) -> bool,
    ) -> bool {
        if other.items.len() < self.items.len() {
            return false;
        }
        (self.items.iter()).all(|a| other.items.iter().any(|b| eq(b, a)))
    }

    /// IsSubsetOf with EsAttrRev (`rev`) or EsAttr, which change
    /// gSubstTrm: it is restored after each failed comparison.
    pub fn is_subset_of_es(
        &self,
        tabs: &Tables,
        subst: &mut Subst,
        other: &AttrCollection,
        rev: bool,
    ) -> bool {
        if other.items.len() < self.items.len() {
            return false;
        }
        let mut c = 0;
        for a in &self.items {
            let (na, la) = tabs.adjust_attr(a);
            for b in &other.items {
                // es_attr fails on other numbers or negations before it
                // touches subst: no copy of subst is needed for them
                let (nb, lb) = tabs.adjust_attr(b);
                if na != nb || a.neg != b.neg {
                    continue;
                }
                if la.is_empty() && lb.is_empty() {
                    c += 1;
                    break;
                }
                // es_trm only fills empty places of subst: a failed match
                // is undone by emptying the places that were empty before
                let filled = filled_places(subst);
                let ok = if rev {
                    es_trm_list(tabs, subst, la, lb)
                } else {
                    es_trm_list(tabs, subst, lb, la)
                };
                if ok {
                    c += 1;
                    break;
                }
                for (k, s) in subst.iter_mut().enumerate() {
                    if filled & (1 << k) == 0 {
                        *s = None;
                    }
                }
            }
        }
        c == self.items.len()
    }

    /// CopyAllowed(aTyp, aOrigin): the attributes of `origin` whose
    /// attribute constructor's type is not the mode of `typ` (or is a
    /// structure)
    pub fn copy_allowed(tabs: &Tables, typ: &Typ, origin: &AttrCollection) -> AttrCollection {
        let mut res = AttrCollection::new();
        assert!(typ.sort == IK_TYP_MODE, "MizAssert 2599");
        let (mod_nr, _) = tabs.adjust_typ(typ);
        for a in &origin.items {
            let nr = tabs.adjusted_attr_nr(a);
            let t = tabs.at(ConstructorsKind::Attribute, nr).typ();
            match t.sort {
                IK_TYP_MODE => {
                    if mod_nr != t.mod_nr {
                        res.insert(tabs, copy_attr(a, &mut CopyCtx::plain(0)));
                    }
                }
                IK_TYP_STRUCT => res.insert(tabs, copy_attr(a, &mut CopyCtx::plain(0))),
                _ => {}
            }
        }
        res
    }
}

/// AttrEquals: the adjusted numbers and the negations (not the
/// arguments)
pub fn attr_equals(tabs: &Tables, a1: &Attr, a2: &Attr) -> bool {
    tabs.adjust_attr(a1).0 == tabs.adjust_attr(a2).0 && a1.neg == a2.neg
}

// ---------------------------------------------------------------------
// Equality (EqTrm, EqTyp, EqFrm, EqAttr)

/// EquateTrmsLists
fn equate_trm_lists(f: &[Trm], a: &[Trm], mut eq: impl FnMut(&Trm, &Trm) -> bool) -> bool {
    for (x, y) in f.iter().zip(a) {
        if !eq(x, y) {
            return false;
        }
    }
    f.len() == a.len()
}

/// EqTrmList
pub fn eq_trm_list(tabs: &Tables, l1: &[Trm], l2: &[Trm]) -> bool {
    equate_trm_lists(l1, l2, |a, b| eq_trm(tabs, a, b))
}

/// EqAttr
pub fn eq_attr(tabs: &Tables, a1: &Attr, a2: &Attr) -> bool {
    let (n1, l1) = tabs.adjust_attr(a1);
    let (n2, l2) = tabs.adjust_attr(a2);
    n1 == n2 && a1.neg == a2.neg && eq_trm_list(tabs, l1, l2)
}

/// EqualClusters with EqAttr
fn equal_clusters_eq(tabs: &Tables, t1: &Typ, t2: &Typ) -> bool {
    t1.lower.is_subset_of(&t2.upper, |a, b| eq_attr(tabs, a, b))
        && t2.lower.is_subset_of(&t1.upper, |a, b| eq_attr(tabs, a, b))
}

/// EqTyp
pub fn eq_typ(tabs: &Tables, t1: &Typ, t2: &Typ) -> bool {
    if t1.sort != t2.sort {
        return false;
    }
    match t1.sort {
        IK_TYP_MODE => {
            if equal_clusters_eq(tabs, t1, t2) {
                let (n1, a1) = tabs.adjust_typ(t1);
                let (n2, a2) = tabs.adjust_typ(t2);
                if n1 == n2 {
                    return eq_trm_list(tabs, a1, a2);
                }
            }
            false
        }
        IK_TYP_STRUCT => {
            equal_clusters_eq(tabs, t1, t2)
                && t1.mod_nr == t2.mod_nr
                && eq_trm_list(tabs, &t1.args, &t2.args)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2048: EqTyp of sort {s}"),
    }
}

/// EqFrm
pub fn eq_frm(tabs: &Tables, f1: &Frm, f2: &Frm) -> bool {
    let f1 = skip_loc_pred(f1);
    let f2 = skip_loc_pred(f2);
    if f1.sort != f2.sort {
        return false;
    }
    match f1.sort {
        IK_FRM_VERUM | IK_FRM_THESIS => true,
        IK_FRM_NEG => eq_frm(tabs, f1.neg_arg(), f2.neg_arg()),
        IK_FRM_QUAL => {
            let (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("EqFrm: bad qualifying formula")
            };
            eq_trm(tabs, t1, t2) && eq_typ(tabs, y1, y2)
        }
        IK_FRM_CONJ => {
            let (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("EqFrm: bad conjunction")
            };
            if c1.len() == c2.len() {
                return c1.iter().zip(c2).all(|(a, b)| eq_frm(tabs, a, b));
            }
            // flatten one level (after SkipLocPred) and compare
            fn flat(c: &[Frm]) -> Vec<&Frm> {
                let mut v = Vec::new();
                for f in c {
                    let f = skip_loc_pred(f);
                    match &f.kind {
                        FrmKind::Conj { conjuncts } if f.sort == IK_FRM_CONJ => {
                            v.extend(conjuncts.iter())
                        }
                        _ => v.push(f),
                    }
                }
                v
            }
            let (l1, l2) = (flat(c1), flat(c2));
            l1.len() == l2.len() && l1.iter().zip(&l2).all(|(a, b)| eq_frm(tabs, a, b))
        }
        IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            n1 == n2 && eq_trm_list(tabs, a1, a2)
        }
        IK_FRM_ATTR => {
            let (n1, a1) = tabs.adjust_pred_frm(ConstructorsKind::Attribute, f1);
            let (n2, a2) = tabs.adjust_pred_frm(ConstructorsKind::Attribute, f2);
            n1 == n2 && eq_trm_list(tabs, a1, a2)
        }
        IK_FRM_PRED => {
            let (n1, a1) = tabs.adjust_pred_frm(ConstructorsKind::Predicate, f1);
            let (n2, a2) = tabs.adjust_pred_frm(ConstructorsKind::Predicate, f2);
            if n1 != n2 {
                return false;
            }
            if n1 == tabs.rq(crate::builtin::RQ_EQUALS_TO) {
                assert!(a1.len() >= 2 && a2.len() >= 2, "EqFrm: nil dereference");
                (eq_trm(tabs, &a1[0], &a2[0]) && eq_trm(tabs, &a1[1], &a2[1]))
                    || (eq_trm(tabs, &a1[1], &a2[0]) && eq_trm(tabs, &a1[0], &a2[1]))
            } else {
                eq_trm_list(tabs, a1, a2)
            }
        }
        IK_FRM_UNIV => {
            let (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("EqFrm: bad universal formula")
            };
            eq_typ(tabs, y1, y2) && eq_frm(tabs, s1, s2)
        }
        IK_FRM_FLEX_CONJ => {
            let (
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
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("EqFrm: bad flex formula")
            };
            eq_frm(tabs, l1, l2) && eq_frm(tabs, r1, r2) && eq_frm(tabs, e1, e2)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2049: EqFrm of sort {s}"),
    }
}

/// EqTrm
pub fn eq_trm(tabs: &Tables, t1: &Trm, t2: &Trm) -> bool {
    let t1 = skip_priv_func(t1);
    let t2 = skip_priv_func(t2);
    if t1.sort == t2.sort {
        match t1.sort {
            IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_EQ_CONST | IK_TRM_FREE_VAR
            | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL => t1.var_nr() == t2.var_nr(),
            IK_TRM_INF_CONST => {
                if t1.var_nr() == t2.var_nr() {
                    return true;
                }
                eq_trm(
                    tabs,
                    &tabs.infer_const(t1.var_nr()).def,
                    &tabs.infer_const(t2.var_nr()).def,
                )
            }
            IK_TRM_FUNCTOR => {
                let (n1, a1) = tabs.adjust_trm(t1);
                let (n2, a2) = tabs.adjust_trm(t2);
                n1 == n2 && eq_trm_list(tabs, a1, a2)
            }
            IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR => {
                let (n1, a1) = t1.func();
                let (n2, a2) = t2.func();
                n1 == n2 && eq_trm_list(tabs, a1, a2)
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
                l1.len() == l2.len()
                    && l2.iter().zip(l1).all(|(a, b)| eq_typ(tabs, a, b))
                    && eq_trm(tabs, s1, s2)
                    && eq_frm(tabs, c1, c2)
            }
            IK_TRM_CHOICE => {
                let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) =
                    (&t1.kind, &t2.kind)
                else {
                    unreachable!()
                };
                eq_typ(tabs, y1, y2)
            }
            IK_TRM_IT | IK_ERROR => true,
            s => panic!("RunTimeError 2050: EqTrm of sort {s}"),
        }
    } else if t1.sort == IK_TRM_INF_CONST {
        eq_trm(tabs, &tabs.infer_const(t1.var_nr()).def, t2)
    } else if t2.sort == IK_TRM_INF_CONST {
        eq_trm(tabs, t1, &tabs.infer_const(t2.var_nr()).def)
    } else {
        false
    }
}

// ---------------------------------------------------------------------
// Matching (EsTrm and the others): the loci of the first argument are
// matched, setting gSubstTrm

/// EsTrmList
pub fn es_trm_list(tabs: &Tables, subst: &mut Subst, f: &[Trm], a: &[Trm]) -> bool {
    equate_trm_lists(f, a, |x, y| es_trm(tabs, subst, x, y))
}

/// EsAttr
pub fn es_attr(tabs: &Tables, subst: &mut Subst, a1: &Attr, a2: &Attr) -> bool {
    let (n1, l1) = tabs.adjust_attr(a1);
    let (n2, l2) = tabs.adjust_attr(a2);
    n1 == n2 && a1.neg == a2.neg && es_trm_list(tabs, subst, l1, l2)
}

/// EsTyp
pub fn es_typ(tabs: &Tables, subst: &mut Subst, f: &Typ, a: &Typ) -> bool {
    if f.sort != a.sort {
        return false;
    }
    if !(f.lower.is_subset_of_es(tabs, subst, &a.upper, true)
        && a.lower.is_subset_of_es(tabs, subst, &f.upper, false))
    {
        return false;
    }
    if f.mod_nr == a.mod_nr {
        return es_trm_list(tabs, subst, &f.args, &a.args);
    }
    match f.sort {
        IK_TYP_MODE => {
            let (n, args) = tabs.adjust_typ(a);
            f.mod_nr == n && es_trm_list(tabs, subst, &f.args, args)
        }
        IK_TYP_STRUCT => false,
        s => panic!("RunTimeError 2102: EsTyp of sort {s}"),
    }
}

/// EsFrm
pub fn es_frm(tabs: &Tables, subst: &mut Subst, f: &Frm, a: &Frm) -> bool {
    let f = skip_loc_pred(f);
    let a = skip_loc_pred(a);
    if f.sort != a.sort {
        return false;
    }
    match f.sort {
        IK_FRM_VERUM | IK_FRM_THESIS => true,
        IK_FRM_NEG => es_frm(tabs, subst, f.neg_arg(), a.neg_arg()),
        IK_FRM_QUAL => {
            let (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }) =
                (&f.kind, &a.kind)
            else {
                panic!("EsFrm: bad qualifying formula")
            };
            es_trm(tabs, subst, t1, t2) && es_typ(tabs, subst, y1, y2)
        }
        IK_FRM_CONJ => {
            let (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) =
                (&f.kind, &a.kind)
            else {
                panic!("EsFrm: bad conjunction")
            };
            c1.len() == c2.len() && c1.iter().zip(c2).all(|(x, y)| es_frm(tabs, subst, x, y))
        }
        IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED => {
            let (n1, a1) = f.pred();
            let (n2, a2) = a.pred();
            n1 == n2 && es_trm_list(tabs, subst, a1, a2)
        }
        IK_FRM_ATTR | IK_FRM_PRED => {
            let (n1, a1) = f.pred();
            let (n2, a2) = a.pred();
            if n1 == n2 {
                return es_trm_list(tabs, subst, a1, a2);
            }
            let c = if f.sort == IK_FRM_ATTR {
                ConstructorsKind::Attribute
            } else {
                ConstructorsKind::Predicate
            };
            let (n, args) = tabs.adjust_pred_frm(c, a);
            n1 == n && es_trm_list(tabs, subst, a1, args)
        }
        IK_FRM_UNIV => {
            let (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) = (&f.kind, &a.kind)
            else {
                panic!("EsFrm: bad universal formula")
            };
            es_typ(tabs, subst, y1, y2) && es_frm(tabs, subst, s1, s2)
        }
        s => panic!("RunTimeError 2103: EsFrm of sort {s}"),
    }
}

/// EsTrm: a locus of `f` not yet substituted gets a copy of `a`
pub fn es_trm(tabs: &Tables, subst: &mut Subst, f: &Trm, a: &Trm) -> bool {
    if f.sort == IK_TRM_LOCUS {
        let nr = f.var_nr();
        let k = usize::try_from(nr)
            .ok()
            .filter(|&k| k < subst.len())
            .unwrap_or_else(|| panic!("gSubstTrm index {nr} out of range"));
        return match &subst[k] {
            None => {
                subst[k] = Some(Rc::new(copy_term(a, &mut CopyCtx::plain(0))));
                true
            }
            Some(s) => {
                if s.sort == IK_TRM_QUA {
                    let TrmKind::Qua { trm, .. } = &s.kind else {
                        unreachable!()
                    };
                    eq_trm(tabs, a, trm)
                } else {
                    eq_trm(tabs, a, s)
                }
            }
        };
    }
    if f.sort == a.sort {
        return match f.sort {
            IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR
            | IK_TRM_EQ_CONST | IK_TRM_INF_CONST | IK_TRM_NUMERAL => f.var_nr() == a.var_nr(),
            IK_TRM_FUNCTOR => {
                let (n1, a1) = f.func();
                let (n2, a2) = a.func();
                if n1 == n2 {
                    return es_trm_list(tabs, subst, a1, a2);
                }
                let (m1, b1) = tabs.adjust_trm(f);
                let (m2, b2) = tabs.adjust_trm(a);
                m1 == m2 && es_trm_list(tabs, subst, b1, b2)
            }
            IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR => {
                let (n1, a1) = f.func();
                let (n2, a2) = a.func();
                n1 == n2 && es_trm_list(tabs, subst, a1, a2)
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
                ) = (&f.kind, &a.kind)
                else {
                    unreachable!()
                };
                if l2.len() != l1.len() {
                    return false;
                }
                for (x, y) in l1.iter().zip(l2) {
                    if !es_typ(tabs, subst, x, y) {
                        return false;
                    }
                }
                es_trm(tabs, subst, s1, s2) && es_frm(tabs, subst, c1, c2)
            }
            IK_TRM_CHOICE => {
                let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) = (&f.kind, &a.kind)
                else {
                    unreachable!()
                };
                es_typ(tabs, subst, y1, y2)
            }
            IK_TRM_IT => true,
            IK_ERROR => false,
            s => panic!("RunTimeError 2104: EsTrm of sort {s}"),
        };
    }
    if a.sort == IK_TRM_INF_CONST {
        return es_trm(tabs, subst, f, &tabs.infer_const(a.var_nr()).def);
    }
    if f.sort == IK_TRM_INF_CONST {
        return es_trm(tabs, subst, &tabs.infer_const(f.var_nr()).def, a);
    }
    if f.sort == IK_TRM_PRIV_FUNC || a.sort == IK_TRM_PRIV_FUNC {
        let mut f = f;
        while f.sort == IK_TRM_PRIV_FUNC {
            if f.func_exp().sort == IK_ERROR {
                return false;
            }
            f = f.func_exp();
        }
        let mut a = a;
        while a.sort == IK_TRM_PRIV_FUNC {
            if a.func_exp().sort == IK_ERROR {
                return false;
            }
            a = a.func_exp();
        }
        return es_trm(tabs, subst, f, a);
    }
    false
}

/// CompEsTyp
pub fn comp_es_typ(tabs: &Tables, subst: &mut Subst, f: &Typ, a: &Typ, exactly: bool) -> bool {
    if f.sort != a.sort {
        return false;
    }
    if f.mod_nr == a.mod_nr {
        return es_trm_list(tabs, subst, &f.args, &a.args);
    }
    if f.sort == IK_TYP_MODE && !exactly {
        let (n, args) = tabs.adjust_typ(a);
        if f.mod_nr == n {
            return es_trm_list(tabs, subst, &f.args, args);
        }
    }
    false
}

// ---------------------------------------------------------------------
// Widening

impl Tables {
    /// TypObj.Widening: the mother type, with the upper cluster
    /// CopyAllowed of the type's; None for the mode `set` (rqAny);
    /// a structure widens to `set` (rqSetMode).
    pub fn widening(&self, t: &Typ, bound_var_nbr: i32) -> Option<Typ> {
        match t.sort {
            IK_TYP_MODE => {
                if t.mod_nr == self.rq(RQ_ANY) {
                    return None;
                }
                let mut l = inst_typ(
                    self.at(ConstructorsKind::Mode, t.mod_nr).typ(),
                    &t.args,
                    bound_var_nbr,
                );
                // A mode widens to an earlier one. Only `object` widens to
                // itself; when a damaged .ere file gives another number for
                // it, the callers would loop for ever (as Pascal does).
                assert!(
                    l.sort != IK_TYP_MODE || l.mod_nr < t.mod_nr,
                    "RunTimeError 2223: Widening: mode {} widens to mode {}",
                    t.mod_nr,
                    l.mod_nr
                );
                l.upper = AttrCollection::copy_allowed(self, t, &t.upper);
                Some(l)
            }
            IK_TYP_STRUCT => Some(new_standard_typ(
                IK_TYP_MODE,
                AttrCollection::new(),
                AttrCollection::new(),
                self.rq(RQ_SET_MODE),
                Vec::new(),
            )),
            s => panic!("RunTimeError 2223: Widening of sort {s}"),
        }
    }

    /// TypObj.WidenToStruct
    pub fn widen_to_struct(&self, t: &Typ, bound_var_nbr: i32) -> Option<Typ> {
        let mut t1 = t.clone();
        while t1.sort == IK_TYP_MODE {
            t1 = self.widening(&t1, bound_var_nbr)?;
        }
        Some(t1)
    }

    /// WidenningPath: the prefixes leading from the structure `nr` to
    /// `target` (gWidStruct, gWidStructFound, gTargetStructNr)
    pub fn widenning_path<'a>(
        &'a self,
        nr: i32,
        target: i32,
        path: &mut Vec<Option<&'a Typ>>,
    ) -> bool {
        let ind = path.len();
        path.push(None);
        let st = self
            .at(ConstructorsKind::StructMode, nr)
            .structure
            .as_ref()
            .expect("not a structure");
        for p in &st.prefixes {
            if p.mod_nr == target {
                path[ind] = Some(p);
                return true;
            }
            if self.widenning_path(p.mod_nr, target, path) {
                path[ind] = Some(p);
                return true;
            }
        }
        path.remove(ind);
        false
    }

    /// TypObj.WideningOf(SourceTyp): `source` widened to the radix type
    /// of `t` (attributes not considered), or None
    pub fn widening_of(&self, t: &Typ, source: Typ, bound_var_nbr: i32) -> Option<Typ> {
        match self.widening_of_ref(t, &source, bound_var_nbr)? {
            Cow::Borrowed(_) => Some(source),
            Cow::Owned(w) => Some(w),
        }
    }

    /// TypObj.WideningOf without copying `source`: Borrowed means `source`
    /// itself is the result
    pub fn widening_of_ref<'s>(
        &self,
        t: &Typ,
        source: &'s Typ,
        bound_var_nbr: i32,
    ) -> Option<Cow<'s, Typ>> {
        match t.sort {
            IK_TYP_MODE => {
                let (mod_nr, _) = self.adjust_typ(t);
                let mut t1: Cow<'s, Typ> = Cow::Borrowed(source);
                while t1.sort == IK_TYP_MODE && t1.mod_nr >= mod_nr {
                    if t1.mod_nr == mod_nr
                        || self.original_nr(ConstructorsKind::Mode, t1.mod_nr) == mod_nr
                    {
                        return Some(t1);
                    }
                    t1 = Cow::Owned(
                        self.widening(&t1, bound_var_nbr)
                            .expect("WideningOf: nil dereference"),
                    );
                }
                let mut res = None;
                if t1.sort == IK_TYP_STRUCT && mod_nr == self.rq(RQ_SET_MODE) {
                    res = Some(new_typ(
                        IK_TYP_MODE,
                        AttrCollection::new(),
                        AttrCollection::new(),
                        self.rq(RQ_SET_MODE),
                        Vec::new(),
                    ));
                }
                if t1.sort == IK_TYP_STRUCT && mod_nr == self.rq(RQ_ANY) {
                    res = Some(new_typ(
                        IK_TYP_MODE,
                        AttrCollection::new(),
                        AttrCollection::new(),
                        self.rq(RQ_ANY),
                        Vec::new(),
                    ));
                }
                res.map(Cow::Owned)
            }
            IK_TYP_STRUCT => {
                let mut t1: Cow<'s, Typ> = Cow::Borrowed(source);
                while t1.sort == IK_TYP_MODE {
                    t1 = Cow::Owned(self.widening(&t1, bound_var_nbr)?);
                }
                if t.mod_nr == t1.mod_nr {
                    return Some(t1);
                }
                let mut t1 = t1.into_owned();
                let fields = |nr: i32| {
                    &self
                        .at(ConstructorsKind::StructMode, nr)
                        .structure
                        .as_ref()
                        .expect("not a structure")
                        .fields
                };
                let f = fields(t.mod_nr);
                if f.is_empty() || !nat_set_is_subset(f, fields(t1.mod_nr)) {
                    return None;
                }
                let mut path = Vec::new();
                if self.widenning_path(t1.mod_nr, t.mod_nr, &mut path) {
                    for p in path {
                        let p = p.expect("gWidStruct: nil item");
                        t1 = inst_typ(p, &t1.args, bound_var_nbr);
                    }
                    return Some(Cow::Owned(t1));
                }
                None
            }
            IK_ERROR => None,
            s => panic!("RunTimeError 2058: WideningOf of sort {s}"),
        }
    }

    /// TypReachable: a cheap pretest whether `narrower` can widen to the
    /// mode of `wider`
    pub fn typ_reachable(&self, wider: &Typ, narrower: &Typ) -> bool {
        if wider.sort != IK_TYP_MODE || narrower.sort != IK_TYP_MODE {
            return true;
        }
        if wider.mod_nr == self.rq(RQ_ANY) {
            return true;
        }
        let mut mod_nr = wider.mod_nr;
        let c = self.at(ConstructorsKind::Mode, mod_nr);
        if c.which_constr_nr != 0 {
            mod_nr = c.which_constr_nr;
        }
        let mut n = narrower;
        while n.sort == IK_TYP_MODE && n.mod_nr >= mod_nr {
            if n.mod_nr == mod_nr || self.original_nr(ConstructorsKind::Mode, n.mod_nr) == mod_nr {
                return true;
            }
            n = self.at(ConstructorsKind::Mode, n.mod_nr).typ();
        }
        false
    }
}

/// NatSet.IsSubsetOf (both sorted)
fn nat_set_is_subset(a: &[i32], b: &[i32]) -> bool {
    if b.len() < a.len() {
        return false;
    }
    let mut j = 0;
    for &k in a {
        while j < b.len() && b[j] < k {
            j += 1;
        }
        if j == b.len() || b[j] != k {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------
// The constructors and the clusters

/// The constructor tables after InitConstructors: each kind has the
/// item 0 (with the incorrect type for the typed kinds)
pub fn init_constructors() -> [Vec<Constr>; 7] {
    ALL_CONSTRUCTORS_KINDS.map(|c| {
        let mut k = Constr::new(c, 0, Vec::new());
        if c.is_typed() {
            k.constr_typ = Some(new_incor_typ());
        }
        vec![k]
    })
}

/// FunctorCluster: an MSortedExtList ordered by CmpFuncCluster. `items`
/// are in insertion order (Items), `index` is fIndex (the sorted order,
/// equal clusters in insertion order).
#[derive(Default, Debug)]
pub struct FClusterList {
    pub items: Vec<Rc<FCluster>>,
    pub index: Vec<usize>,
}

impl FClusterList {
    /// Find: the leftmost index (in the sorted order) not below the key
    fn find(&self, tabs: &Tables, key: &Trm) -> (bool, usize) {
        let mut found = false;
        let mut l: isize = 0;
        let mut h: isize = self.index.len() as isize - 1;
        while l <= h {
            let i = (l + h) >> 1;
            let c = tabs.cmp_func_trm(&self.items[self.index[i as usize]].cluster_term, key);
            if c < 0 {
                l = i + 1;
            } else {
                h = i - 1;
                if c == 0 {
                    found = true;
                }
            }
        }
        (found, l as usize)
    }

    /// Insert (InsertExt + AddExtObject): placed after the equal ones
    /// (FindRight)
    pub fn insert(&mut self, tabs: &Tables, cl: FCluster) {
        let (found, mut i) = self.find(tabs, &cl.cluster_term);
        if found {
            while i < self.index.len()
                && tabs.cmp_func_trm(&self.items[self.index[i]].cluster_term, &cl.cluster_term) == 0
            {
                i += 1;
            }
        }
        self.index.insert(i, self.items.len());
        self.items.push(Rc::new(cl));
    }

    /// FindInterval: the interval (in the sorted order) of the clusters
    /// whose term is equal to `key` by CmpFuncTrm
    pub fn find_interval(&self, tabs: &Tables, key: &Trm) -> Option<(usize, usize)> {
        let (found, left) = self.find(tabs, key);
        if !found {
            return None;
        }
        let mut right = left + 1;
        while right < self.index.len()
            && tabs.cmp_func_trm(&self.items[self.index[right]].cluster_term, key) == 0
        {
            right += 1;
        }
        Some((left, right - 1))
    }

    /// AtIndex
    pub fn at_index(&self, i: usize) -> &Rc<FCluster> {
        &self.items[self.index[i]]
    }
}

// ---------------------------------------------------------------------
// The procedures that use the global state

impl Kernel {
    /// CopyTrmType: the type of a term, without rounding up
    pub fn copy_trm_type(&self, t: &Trm) -> Typ {
        match t.sort {
            IK_TRM_BOUND => {
                let nr = t.var_nr();
                usize::try_from(nr)
                    .ok()
                    .and_then(|i| self.bound_var.get(i).cloned().flatten())
                    .unwrap_or_else(|| panic!("CopyTrmType: BoundVar[{nr}] is nil"))
            }
            IK_TRM_CONSTANT => {
                let nr = t.var_nr();
                let mut typ = self.fixed_var[nr as usize]
                    .typ
                    .clone()
                    .unwrap_or_else(|| panic!("CopyTrmType: FixedVar[{nr}].nTyp is nil"));
                let bvn = self.bound_var_nbr;
                within_typ(&mut typ, &mut |v| change_bound(v, bvn));
                typ
            }
            IK_TRM_INF_CONST => self.tabs.infer_const(t.var_nr()).typ.clone(),
            IK_TRM_NUMERAL => self
                .non_zero_typ
                .clone()
                .expect("CopyTrmType: NonZeroTyp is nil"),
            IK_TRM_LOCUS => {
                let nr = t.var_nr();
                usize::try_from(nr)
                    .ok()
                    .and_then(|i| self.loc_arg_typ.get(i).cloned().flatten())
                    .unwrap_or_else(|| panic!("CopyTrmType: LocArgTyp[{nr}] is nil"))
            }
            IK_TRM_SCH_FUNC => {
                let (nr, _) = t.func();
                self.cur_sch_func_typ[(nr - 1) as usize].clone()
            }
            IK_TRM_PRIV_FUNC => {
                let (nr, args) = t.func();
                inst_typ(
                    &self.loc_func_def[(nr - 1) as usize].func_typ,
                    args,
                    self.bound_var_nbr,
                )
            }
            IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG => {
                let (nr, args) = t.func();
                let c = self.tabs.at(constructor_kind(t.sort), nr);
                inst_typ(c.typ(), args, self.bound_var_nbr)
            }
            IK_TRM_FRAENKEL => new_standard_typ(
                IK_TYP_MODE,
                AttrCollection::new(),
                AttrCollection::new(),
                self.tabs.rq(RQ_SET_MODE),
                Vec::new(),
            ),
            IK_TRM_CHOICE => match &t.kind {
                TrmKind::Choice { typ } => (**typ).clone(),
                _ => unreachable!(),
            },
            IK_TRM_IT => self.it_typ.clone().expect("CopyTrmType: ItTyp is nil"),
            IK_TRM_QUA => match &t.kind {
                TrmKind::Qua { typ, .. } => (**typ).clone(),
                _ => unreachable!(),
            },
            IK_ERROR => new_incor_typ(),
            s => panic!("RunTimeError 2054: CopyTrmType of sort {s}"),
        }
    }

    /// The Search of gTermCollection (by CompareTrms)
    fn search_tt(&self, t: &Trm) -> (bool, usize) {
        let tabs = &self.tabs;
        let size = size_of_trm(t);
        sorted_search(&self.term_collection, |p| {
            compare_trms_sized(tabs, p.size, &p.trm, size, t)
        })
    }

    /// GetTrmType: the type of a term; for functor, selector and
    /// aggregate terms the rounded up one of gTermCollection
    pub fn get_trm_type(&mut self, t: &Trm) -> Typ {
        if is_func_like(t.sort) {
            let (found, i) = self.search_tt(t);
            let pair = if found {
                self.term_collection[i].clone()
            } else {
                self.insert_term_in_tt_coll(t)
            };
            let typ = pair.typ.borrow().clone();
            typ
        } else {
            self.copy_trm_type(t)
        }
    }

    /// InsertTermInTTColl: inserts the subterms and the term (with its
    /// rounded up type) into gTermCollection; gives the pair (Pascal: its
    /// index, found by pointer since the rounding up inserts more pairs).
    /// The pair is in the collection while its type is rounded up, so
    /// the rounding up can see its intermediate type.
    pub fn insert_term_in_tt_coll(&mut self, t: &Trm) -> Rc<TTPair> {
        if is_func_like(t.sort) {
            for a in t.func().1 {
                let a = skip_priv_func(a);
                if is_func_like(a.sort) {
                    self.insert_term_in_tt_coll(a);
                }
            }
        }
        let (found, place) = self.search_tt(t);
        if found {
            return self.term_collection[place].clone();
        }
        let trm = copy_term(t, &mut CopyCtx::plain(self.bound_var_nbr));
        let typ = self.copy_trm_type(t);
        let pair = Rc::new(TTPair {
            term_scope: self.term_scope,
            size: size_of_trm(&trm),
            trm,
            typ: RefCell::new(typ.clone()),
        });
        self.term_collection.insert(place, pair.clone());
        let mut typ = self.round_up_trm_type_with_type(typ, t, Some(&pair));
        let clu = RefCell::new(typ.upper.clone());
        self.round_up_cluster(&clu, &typ);
        typ.upper = clu.into_inner();
        *pair.typ.borrow_mut() = typ;
        assert!(
            self.term_collection.iter().any(|p| Rc::ptr_eq(p, &pair)),
            "MizAssert 2888"
        );
        pair
    }

    /// RoundUpTrmTypeWithType: rounds up `typ` (the type of `t`) by the
    /// functor clusters of `t`. With `pair`, `typ` is the nTyp of that
    /// pair of gTermCollection, which is kept equal to it.
    pub fn round_up_trm_type_with_type(
        &mut self,
        mut typ: Typ,
        t: &Trm,
        pair: Option<&Rc<TTPair>>,
    ) -> Typ {
        if !is_func_like(t.sort) {
            return typ;
        }
        let mut clu = typ.upper.clone();
        let Some((left, right)) = self.functor_cluster.find_interval(&self.tabs, t) else {
            return typ;
        };
        let mut done: Vec<usize> = Vec::new();
        let mut i = left;
        while i <= right {
            if !done.contains(&i) {
                let fc = self.functor_cluster.at_index(i).clone();
                let cell = RefCell::new(clu);
                let ok = self.round_up_with_fcluster(&fc, t, &typ, &cell);
                clu = cell.into_inner();
                if ok {
                    let cell = RefCell::new(clu);
                    self.round_up_cluster(&cell, &typ);
                    typ.upper = cell.into_inner();
                    if let Some(p) = pair {
                        p.typ.borrow_mut().upper = typ.upper.clone();
                    }
                    if !typ.upper.consistent {
                        break;
                    }
                    clu = typ.upper.clone();
                    done.push(i);
                    if fc.cluster_type.is_some() {
                        i = left;
                        continue;
                    }
                } else if fc.cluster_type.is_none() {
                    done.push(i);
                }
            }
            i += 1;
        }
        typ
    }

    /// RoundUpTrmType
    pub fn round_up_trm_type(&mut self, t: &Trm) -> Typ {
        let t = skip_priv_func(t);
        let typ = self.copy_trm_type(t);
        self.round_up_trm_type_with_type(typ, t, None)
    }

    /// RoundUpWith(fCluster, fTrm, fTyp, fClusterPtr): if the functor
    /// cluster applies to `t` (of type `typ`), its consequent is added to
    /// `clu`.
    #[allow(clippy::needless_range_loop)] // parallel arrays indexed as in Pascal
    pub fn round_up_with_fcluster(
        &mut self,
        fc: &FCluster,
        t: &Trm,
        typ: &Typ,
        clu: &RefCell<AttrCollection>,
    ) -> bool {
        let mut result = false;
        reset_subst(&mut self.subst);
        let l_subst = self.subst.clone();
        let mut eq = es_trm(&self.tabs, &mut self.subst, &fc.cluster_term, t)
            && self.check_loci_types(&fc.primaries);
        if !eq && t.sort == IK_TRM_FUNCTOR {
            let (nr, args) = t.func();
            let c = self.tabs.at(ConstructorsKind::Functor, nr);
            if c.has_property(PropertyKind::Commutativity) {
                let l_trm = new_func_trm(nr, swap_arguments(args, c.first_arg, c.second_arg));
                for k in 1..=2 * MAX_ARG_NBR {
                    if self.subst[k].is_some() && l_subst[k].is_none() {
                        self.subst[k] = None;
                    }
                }
                eq = es_trm(&self.tabs, &mut self.subst, &fc.cluster_term, &l_trm)
                    && self.check_loci_types(&fc.primaries);
            }
        }
        'one: {
            if eq {
                if let Some(ct) = &fc.cluster_type {
                    let Some(l_typ) = self.tabs.widening_of_ref(ct, typ, self.bound_var_nbr) else {
                        break 'one;
                    };
                    if !comp_es_typ(&self.tabs, &mut self.subst, ct, &l_typ, false)
                        || !ct.lower.is_subset_of_es(
                            &self.tabs,
                            &mut self.subst,
                            &l_typ.upper,
                            true,
                        )
                        || !self.check_loci_types(&fc.primaries)
                    {
                        break 'one;
                    }
                }
                let snap = self.subst.clone();
                let inst = inst_of_subst(&snap);
                let mut ctx = CopyCtx::inst(&inst, self.bound_var_nbr);
                clu.borrow_mut()
                    .enlarge_by(&self.tabs, &fc.consequent.upper.borrow(), &mut ctx);
                result = true;
            }
        }
        reset_subst(&mut self.subst);
        result
    }

    /// CheckLociTypes: whether the terms substituted for the loci (in
    /// gSubstTrm) have the types of the loci `list`, the substitution
    /// being extended by matching the types; with backtracking over the
    /// widenings of the substituted terms' types.
    #[allow(clippy::needless_range_loop)] // parallel arrays indexed as in Pascal
    pub fn check_loci_types(&mut self, list: &[Typ]) -> bool {
        enum Step {
            Again(Typ),
            BackTrack,
            Widen,
        }
        let count = list.len();
        let mut locus = count;
        while locus != 0 && self.subst[locus].is_none() {
            locus -= 1;
        }
        if locus == 0 {
            // nothing substituted: no work and no stacks to allocate
            return true;
        }
        // the indices used below stay under count + 1 (Pascal: 2 * MaxArgNbr)
        let mut l_subst: Vec<Subst> = (0..=count).map(|_| empty_subst()).collect();
        let mut l_subst_typ: Vec<Option<Typ>> = vec![None; count + 1];
        let differs = |a: &Option<Rc<Trm>>, b: &Option<Rc<Trm>>| match (a, b) {
            (None, None) => false,
            (Some(x), Some(y)) => !Rc::ptr_eq(x, y),
            _ => true,
        };
        'outer: while locus != 0 {
            let t = self.subst[locus].clone().expect("MizAssert 2558");
            l_subst[locus - 1] = self.subst.clone();
            let w = self.get_trm_type(&t);
            locus -= 1;
            self.subst = l_subst[locus].clone();
            let target = &list[locus];
            let decreasing = target.lower.items.is_empty()
                || target
                    .lower
                    .is_subset_of_es(&self.tabs, &mut self.subst, &w.upper, true);
            let mut step = if decreasing {
                Step::Again(w)
            } else {
                Step::BackTrack
            };
            loop {
                step = match step {
                    Step::Again(w) => {
                        match self.tabs.widening_of(&list[locus], w, self.bound_var_nbr) {
                            Some(w) => {
                                let ok = comp_es_typ(
                                    &self.tabs,
                                    &mut self.subst,
                                    &list[locus],
                                    &w,
                                    false,
                                );
                                l_subst_typ[locus] = Some(w);
                                if ok {
                                    while locus != 0 && self.subst[locus].is_none() {
                                        locus -= 1;
                                    }
                                    continue 'outer;
                                }
                                for i in 1..=locus {
                                    if differs(&self.subst[i], &l_subst[locus][i]) {
                                        self.subst[i] = None;
                                    }
                                }
                                Step::Widen
                            }
                            None => Step::BackTrack,
                        }
                    }
                    Step::BackTrack => {
                        loop {
                            l_subst_typ[locus] = None;
                            locus += 1;
                            let mut ll = locus;
                            loop {
                                ll += 1;
                                if ll >= count || self.subst[ll].is_some() {
                                    break;
                                }
                            }
                            if ll >= count {
                                reset_subst(&mut self.subst);
                                return false;
                            }
                            locus = ll - 1;
                            let st = l_subst_typ[locus]
                                .as_ref()
                                .expect("CheckLociTypes: nil dereference");
                            if (st.sort == IK_TYP_MODE || st.mod_nr != 1)
                                && list[locus].sort == IK_TYP_MODE
                                && self
                                    .tabs
                                    .original_nr(ConstructorsKind::Mode, list[locus].mod_nr)
                                    == 0
                            {
                                break;
                            }
                        }
                        Step::Widen
                    }
                    Step::Widen => {
                        let st = l_subst_typ[locus]
                            .take()
                            .expect("CheckLociTypes: nil dereference");
                        match self.tabs.widening(&st, self.bound_var_nbr) {
                            None => Step::BackTrack,
                            Some(w) => {
                                for i in 1..=locus {
                                    if differs(&self.subst[i], &l_subst[locus][i]) {
                                        self.subst[i] = None;
                                    }
                                }
                                Step::Again(w)
                            }
                        }
                    }
                };
            }
        }
        true
    }

    /// AttrCollection.RoundUpWith(aTyp) =
    /// ConditionalCluster.RoundUpCluster
    pub fn round_up_with(&mut self, clu: AttrCollection, typ: &Typ) -> AttrCollection {
        let cell = RefCell::new(clu);
        self.round_up_cluster(&cell, typ);
        cell.into_inner()
    }

    /// ConstrTypObj.RoundUp: the upper cluster of the constructor's type
    /// (its lower cluster, with the mother mode's upper one for modes)
    /// rounded up, the loci typed by the constructor's arguments
    pub fn round_up_constr(&mut self, c: ConstructorsKind, k: usize) {
        let k_nr = k as i32;
        let ct = self.tabs.at(c, k_nr).typ().clone();
        let mut clu = ct.lower.clone();
        if ct.sort == IK_TYP_MODE {
            let mother = self.tabs.at(ConstructorsKind::Mode, ct.mod_nr).typ();
            let cl = inst_cluster(&mother.upper, &ct.args, self.bound_var_nbr);
            clu.enlarge_by(&self.tabs, &cl, &mut CopyCtx::plain(self.bound_var_nbr));
        }
        let prims = self.tabs.at(c, k_nr).primaries.clone();
        self.set_loc_arg_typ(&prims);
        let clu = self.round_up_with(clu, &ct);
        self.tabs.constr[c.index()][k]
            .constr_typ
            .as_mut()
            .unwrap()
            .upper = clu;
    }

    /// move(aList.Items^, LocArgTyp\[1], aList.Count*sizeof(pointer))
    pub fn set_loc_arg_typ(&mut self, list: &[Typ]) {
        assert!(
            list.len() < self.loc_arg_typ.len(),
            "LocArgTyp overflow (no range check in Pascal)"
        );
        for (k, t) in list.iter().enumerate() {
            self.loc_arg_typ[k + 1] = Some(t.clone());
        }
    }
}

// ---------------------------------------------------------------------
// The analyzer's part of correl: the formula constructors, Within...,
// instantiation, the type checking of arguments (CheckTypes, Agree,
// CheckArgType, CheckLociTypesN), IsWiderThan, AdjustedType,
// ReconAggregTrm, the scopes of gTermCollection and the local
// definitions (FixedVar, LocFuncDef, LocPredDef, CurSchFuncTyp).

/// FrmObj.CopyFormula without instantiation (not a `clone`: the copies
/// of flexary and binary formulas get the pattern number 0).
pub fn cp_frm(f: &Frm) -> Frm {
    copy_frm(f, &mut CopyCtx::plain(0))
}

/// FixedVar\[i] (the identifier nIdent is kept by the XML writer, see
/// `OutVrfFile::fixed_var_ident`)
#[derive(Clone, Debug, Default)]
pub struct FixedVarRec {
    pub typ: Option<Typ>,
    pub exp: bool,
    pub def: Option<Trm>,
    pub skel_const_nr: i32,
}

/// FuncDefObj (LocFuncDef items)
#[derive(Clone, Debug)]
pub struct FuncDef {
    pub id: i32,
    pub primaries: Vec<Typ>,
    pub func_def: Trm,
    pub func_typ: Typ,
}

/// LocPredDefObj (LocPredDef items)
#[derive(Clone, Debug)]
pub struct LocPredDef {
    pub id: i32,
    pub primaries: Vec<Typ>,
    pub pred_def: Frm,
}

/// NewNeg: a negation of a negation is its argument (Pascal leaves the
/// outer object, which shares the argument; it is never used again)
pub fn new_neg(arg: Frm) -> Frm {
    new_neg_dis(arg)
}

/// FrmObj.SetPidIfKind
pub fn set_pid_if_kind(f: &mut Frm, kind: u8, patt_nr: i32) {
    if f.sort == kind && f.patt_nr == 0 {
        f.patt_nr = patt_nr;
    }
}

/// NewConjFrm: no conjunct is verum, one is itself
pub fn new_conj_frm(mut list: Vec<Frm>) -> Frm {
    match list.len() {
        0 => new_verum(),
        1 => list.pop().unwrap(),
        _ => new_conj_frm_obj(list),
    }
}

/// NewConj: flattens conjunctions, drops verum, an error makes an error
pub fn new_conj(arg1: Frm, arg2: Frm) -> Frm {
    match arg1.sort {
        IK_ERROR => return new_incor_frm(),
        IK_FRM_VERUM => return arg2,
        IK_FRM_CONJ => {
            let mut arg1 = arg1;
            let FrmKind::Conj { conjuncts } = &mut arg1.kind else {
                unreachable!()
            };
            match arg2.sort {
                IK_FRM_CONJ => {
                    let FrmKind::Conj { conjuncts: c2 } = arg2.kind else {
                        unreachable!()
                    };
                    conjuncts.extend(c2);
                }
                IK_FRM_VERUM => {}
                IK_ERROR => return new_incor_frm(),
                _ => conjuncts.push(arg2),
            }
            return arg1;
        }
        _ => {}
    }
    match arg2.sort {
        IK_ERROR => new_incor_frm(),
        IK_FRM_VERUM => arg1,
        IK_FRM_CONJ => {
            let mut arg2 = arg2;
            let FrmKind::Conj { conjuncts } = &mut arg2.kind else {
                unreachable!()
            };
            conjuncts.insert(0, arg1);
            arg2
        }
        _ => new_conj_frm(vec![arg1, arg2]),
    }
}

pub const PID_IMPL: i32 = -4;
pub const PID_IMPL_AND: i32 = -5;
pub const PID_IMPL_RIGHT_NOT: i32 = -6;
pub const PID_IFF: i32 = -7;
pub const PID_OR: i32 = -8;
pub const PID_OR_AND: i32 = -9;
pub const PID_OR_LEFT_NOT: i32 = -10;
pub const PID_OR_RIGHT_NOT: i32 = -11;

/// NewImpl
pub fn new_impl(arg1: Frm, arg2: Frm) -> Frm {
    let mut neg1 = new_neg_dis(arg2);
    set_pid_if_kind(&mut neg1, IK_FRM_NEG, PID_IMPL_RIGHT_NOT);
    let mut conj = new_conj(arg1, neg1);
    set_pid_if_kind(&mut conj, IK_FRM_CONJ, PID_IMPL_AND);
    let mut neg2 = new_neg_dis(conj);
    set_pid_if_kind(&mut neg2, IK_FRM_NEG, PID_IMPL);
    neg2
}

/// NewDisj
pub fn new_disj(arg1: Frm, arg2: Frm) -> Frm {
    let mut neg0 = new_neg_dis(arg1);
    set_pid_if_kind(&mut neg0, IK_FRM_NEG, PID_OR_LEFT_NOT);
    let mut neg1 = new_neg_dis(arg2);
    set_pid_if_kind(&mut neg1, IK_FRM_NEG, PID_OR_RIGHT_NOT);
    let mut conj = new_conj(neg0, neg1);
    set_pid_if_kind(&mut conj, IK_FRM_CONJ, PID_OR_AND);
    let mut neg2 = new_neg_dis(conj);
    set_pid_if_kind(&mut neg2, IK_FRM_NEG, PID_OR);
    neg2
}

/// NewBicond
pub fn new_bicond(arg1: Frm, arg2: Frm) -> Frm {
    let l = new_impl(cp_frm(&arg1), cp_frm(&arg2));
    let mut conj = new_conj(l, new_impl(arg2, arg1));
    set_pid_if_kind(&mut conj, IK_FRM_CONJ, PID_IFF);
    conj
}

/// NewUnivI
pub fn new_univ_i(var_id: i32, typ: Typ, scope: Frm) -> Frm {
    if typ.sort == IK_ERROR || scope.sort == IK_ERROR {
        return new_incor_frm();
    }
    Frm {
        sort: IK_FRM_UNIV,
        patt_nr: 0,
        kind: FrmKind::Univ {
            var_id,
            typ: Box::new(typ),
            scope: Box::new(scope),
        },
    }
}

/// NewEqFrm
pub fn new_eq_frm(tabs: &Tables, left: Trm, right: Trm) -> Frm {
    if left.sort == IK_ERROR || right.sort == IK_ERROR {
        return new_incor_frm();
    }
    new_pred_frm(
        IK_FRM_PRED,
        tabs.rq(crate::builtin::RQ_EQUALS_TO),
        vec![left, right],
        0,
    )
}

impl Frm {
    /// NegFrmPtr(aFrm)^.NegArg (owned)
    pub fn into_neg_arg(self) -> Frm {
        match self.kind {
            FrmKind::Neg { arg } => *arg,
            _ => panic!("NegArg of a non-negation"),
        }
    }

    /// LocPredFrmPtr(aFrm)^.PredExp (owned)
    pub fn into_pred_exp(self) -> Frm {
        match self.kind {
            FrmKind::LocPred { exp, .. } => *exp,
            _ => panic!("PredExp of a non-private-predicate formula"),
        }
    }

    /// NegFrmPtr(aFrm)^.NegArg
    pub fn neg_arg_ref(&self) -> &Frm {
        self.neg_arg()
    }

    /// LocPredFrmPtr(aFrm)^.PredExp
    pub fn pred_exp_ref(&self) -> &Frm {
        self.pred_exp()
    }

    /// FlexFrmPtr(aFrm)^.nExpansion (owned)
    pub fn into_flex_expansion(self) -> Frm {
        match self.kind {
            FrmKind::Flex { expansion, .. } => *expansion,
            _ => panic!("nExpansion of a non-flexary formula"),
        }
    }
}

// --- Within... (WithinTerm, WithinType, WithinFormula with a DoInTrm
// procedure; IncBounVarNbr is false in the analyzer)

/// WithinTrm: `p` is applied to the variables and `it`
pub fn within_trm(t: &mut Trm, p: &mut dyn FnMut(&mut Trm)) {
    match t.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
        | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_IT => p(t),
        IK_TRM_NUMERAL | IK_ERROR => {}
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
            let TrmKind::Func { args, .. } = &mut t.kind else {
                unreachable!()
            };
            within_trm_list(args, p);
        }
        IK_TRM_PRIV_FUNC => {
            let TrmKind::PrivFunc { args, exp, .. } = &mut t.kind else {
                unreachable!()
            };
            within_trm_list(args, p);
            within_trm(exp, p);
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
            for a in lambda_args.iter_mut() {
                within_typ(a, p);
            }
            within_trm(scope, p);
            within_frm(compr, p);
        }
        IK_TRM_CHOICE => {
            let TrmKind::Choice { typ } = &mut t.kind else {
                unreachable!()
            };
            within_typ(typ, p);
        }
        s => panic!("RunTimeError 2053: WithinTrm of sort {s}"),
    }
}

/// WithinTrmList: lists of MaxElemNbr or more terms are the run-time
/// error 2018 (after the first MaxElemNbr are processed)
pub fn within_trm_list(l: &mut [Trm], p: &mut dyn FnMut(&mut Trm)) {
    for t in l.iter_mut().take(MAX_ELEM_NBR) {
        within_trm(t, p);
    }
    assert!(l.len() < MAX_ELEM_NBR, "RunTimeError 2018");
}

pub fn within_attr_coll(c: &mut AttrCollection, p: &mut dyn FnMut(&mut Trm)) {
    for a in c.items.iter_mut() {
        within_trm_list(&mut a.args, p);
    }
}

/// WithinTyp (TypObj.WithinType)
pub fn within_typ(t: &mut Typ, p: &mut dyn FnMut(&mut Trm)) {
    within_attr_coll(&mut t.lower, p);
    within_attr_coll(&mut t.upper, p);
    if t.sort == IK_TYP_MODE || t.sort == IK_TYP_STRUCT {
        within_trm_list(&mut t.args, p);
    }
}

/// WithinFormula (FrmObj.WithinFrm)
pub fn within_frm(f: &mut Frm, p: &mut dyn FnMut(&mut Trm)) {
    match &mut f.kind {
        FrmKind::Qual { trm, typ } => {
            within_trm(trm, p);
            within_typ(typ, p);
        }
        FrmKind::Univ { typ, scope, .. } => {
            within_typ(typ, p);
            within_frm(scope, p);
        }
        FrmKind::Conj { conjuncts } => {
            for c in conjuncts.iter_mut() {
                within_frm(c, p);
            }
        }
        FrmKind::Bin { left, right } => {
            within_frm(left, p);
            within_frm(right, p);
        }
        FrmKind::Neg { arg } => within_frm(arg, p),
        FrmKind::Pred { args, .. } => within_trm_list(args, p),
        FrmKind::LocPred { args, exp, .. } => {
            within_trm_list(args, p);
            within_frm(exp, p);
        }
        FrmKind::Uniq => {}
        FrmKind::Flex {
            left_orig,
            right_orig,
            left_trm,
            right_trm,
            expansion,
        } => {
            within_frm(left_orig, p);
            within_frm(right_orig, p);
            within_frm(expansion, p);
            within_trm(left_trm, p);
            within_trm(right_trm, p);
        }
    }
}

/// RemoveQua: `qua` terms in the list are replaced by their terms
pub fn remove_qua(l: &mut [Trm]) {
    for t in l.iter_mut() {
        if t.sort == IK_TRM_QUA {
            let TrmKind::Qua { trm, .. } = std::mem::replace(&mut t.kind, TrmKind::Uniq) else {
                unreachable!()
            };
            *t = *trm;
        }
    }
}

/// The terms of `l` behind the term after `n` superfluous ones (AdjustTyp
/// and the like); the result of skip_superfluous for callers that own
/// the list.
pub fn skip_superfluous_owned(l: Vec<Trm>, n: u8) -> Vec<Trm> {
    let n = n as usize;
    assert!(
        n <= l.len(),
        "nil dereference skipping superfluous arguments"
    );
    l.into_iter().skip(n).collect()
}

impl Tables {
    /// AdjustFrm
    pub fn adjust_frm<'a>(&self, f: &'a Frm) -> (i32, &'a [Trm]) {
        self.adjust_pred_frm(ConstructorsKind::Predicate, f)
    }

    /// AdjustAttrFrm
    pub fn adjust_attr_frm<'a>(&self, f: &'a Frm) -> (i32, &'a [Trm]) {
        self.adjust_pred_frm(ConstructorsKind::Attribute, f)
    }

    /// TypObj.EqRadices
    pub fn eq_radices(&self, t1: &Typ, t2: &Typ) -> bool {
        if t1.sort != t2.sort {
            return false;
        }
        match t1.sort {
            IK_TYP_MODE => {
                let (n1, a1) = self.adjust_typ(t1);
                let (n2, a2) = self.adjust_typ(t2);
                n1 == n2 && eq_trm_list(self, a1, a2)
            }
            IK_TYP_STRUCT => t1.mod_nr == t2.mod_nr && eq_trm_list(self, &t1.args, &t2.args),
            s => panic!("RunTimeError 2051: EqRadices of sort {s}"),
        }
    }

    /// TypObj.DecreasingAttrs with EqAttr
    pub fn decreasing_attrs_eq(&self, t: &Typ, target: &Typ) -> bool {
        if target.lower.items.is_empty() {
            return true;
        }
        target
            .lower
            .is_subset_of(&t.upper, |a, b| eq_attr(self, a, b))
    }

    /// EqualClusters with EqAttr
    pub fn equal_clusters_eq_attr(&self, t1: &Typ, t2: &Typ) -> bool {
        equal_clusters_eq(self, t1, t2)
    }

    /// TypObj.IsWiderThan (the argument is consumed)
    pub fn is_wider_than(&self, t: &Typ, mut other: Typ, bound_var_nbr: i32) -> bool {
        if !self.decreasing_attrs_eq(&other, t) {
            return false;
        }
        match t.sort {
            IK_TYP_MODE => {
                let (mod_nr, _) = self.adjust_typ(t);
                while other.sort == IK_TYP_MODE && other.mod_nr >= mod_nr {
                    if self.eq_radices(t, &other) {
                        return true;
                    }
                    other = self
                        .widening(&other, bound_var_nbr)
                        .expect("IsWiderThan: nil dereference");
                }
                let mut res = false;
                if other.sort == IK_TYP_STRUCT && mod_nr == self.rq(RQ_SET_MODE) {
                    res = true;
                }
                if other.sort == IK_TYP_STRUCT && mod_nr == self.rq(RQ_ANY) {
                    res = true;
                }
                res
            }
            IK_TYP_STRUCT => match self.widening_of(t, other, bound_var_nbr) {
                None => false,
                Some(w) => self.eq_radices(t, &w),
            },
            _ => false,
        }
    }

    /// AdjustedType: the type with the adjusted mode and arguments,
    /// without the pattern number
    pub fn adjusted_type(&self, t: &Typ) -> Typ {
        let (nr, args) = match t.sort {
            IK_TYP_MODE => {
                let (n, a) = self.adjust_typ(t);
                (n, a.to_vec())
            }
            IK_TYP_STRUCT => (t.mod_nr, t.args.clone()),
            IK_ERROR => (0, Vec::new()),
            s => panic!("RunTimeError 2133: AdjustedType of sort {s}"),
        };
        new_typ(t.sort, t.lower.clone(), t.upper.clone(), nr, args)
    }
}

impl Kernel {
    /// The BoundVarNbr of the analyzer as the i32 of CopyCtx
    fn bvn(&self) -> i32 {
        self.bound_var_nbr
    }

    /// InstTrm
    pub fn inst_trm(&self, t: &Trm, list: &TrmList) -> Trm {
        let inst = inst_of_list(list);
        copy_term(t, &mut CopyCtx::inst(&inst, self.bvn()))
    }

    /// InstFrm
    pub fn inst_frm(&self, f: &Frm, list: &TrmList) -> Frm {
        let inst = inst_of_list(list);
        copy_frm(f, &mut CopyCtx::inst(&inst, self.bvn()))
    }

    /// TypObj.InstTyp
    pub fn inst_typ_k(&self, t: &Typ, list: &TrmList) -> Typ {
        inst_typ(t, list, self.bvn())
    }

    /// TypObj.RoundUp
    pub fn typ_round_up(&mut self, t: &mut Typ) {
        let clu = t.upper.clone();
        t.upper = self.round_up_with(clu, t);
    }

    /// MarkTermsInTTColl
    pub fn mark_terms_in_tt_coll(&mut self) {
        self.term_scope += 1;
    }

    /// RemoveTermsFromTTColl
    pub fn remove_terms_from_tt_coll(&mut self) {
        self.term_scope -= 1;
        let scope = self.term_scope;
        self.term_collection.retain(|p| p.term_scope <= scope);
    }

    /// CreateArgList(aLength): the terms gSubstTrm[1..aLength]
    pub fn create_arg_list(&self, n: usize) -> TrmList {
        (1..=n)
            .map(|k| {
                (**self.subst[k]
                    .as_ref()
                    .unwrap_or_else(|| panic!("CreateArgList: gSubstTrm[{k}] is nil")))
                .clone()
            })
            .collect()
    }

    /// The gTrmList/InsertArgument filling of gSubstTrm (and gExactly):
    /// the terms of `list` go to the positions `pos` in order
    pub fn insert_arguments(&mut self, list: &[Trm], pos: impl Iterator<Item = usize>, err: i32) {
        let mut it = list.iter();
        for p in pos {
            let t = it.next().unwrap_or_else(|| panic!("MizAssert 2537"));
            if t.sort == IK_TRM_EXACTLY {
                self.exactly[p] = true;
            }
            self.subst[p] = Some(Rc::new(t.clone()));
        }
        assert!(it.next().is_none(), "MizAssert {err}");
    }

    /// CheckTypes: whether the arguments `list` fit the pattern; fills
    /// gSubstTrm
    pub fn check_types(&mut self, prim_types: &[Typ], visible: &[i32], list: &[Trm]) -> bool {
        reset_subst(&mut self.subst);
        self.exactly.fill(false);
        let mut res = list.is_empty();
        if !prim_types.is_empty() {
            self.insert_arguments(list, visible.iter().map(|&v| v as usize), 2538);
            res = self.check_arg_type(prim_types, prim_types.len());
        }
        res
    }

    /// Agree: whether the arguments have the types `typs`
    pub fn agree(&mut self, list: &[Trm], typs: &[Typ]) -> bool {
        reset_subst(&mut self.subst);
        self.exactly.fill(false);
        let mut res = list.is_empty();
        if !typs.is_empty() {
            self.insert_arguments(list, 1..=typs.len(), 2559);
            res = self.check_arg_type(typs, typs.len());
        }
        res
    }

    /// CheckArgType: the type of the argument fk fits aPrim[fk-1], with
    /// backtracking over the widenings and the earlier arguments
    #[allow(clippy::needless_range_loop)] // parallel arrays indexed as in Pascal
    pub fn check_arg_type(&mut self, prim: &[Typ], fk: usize) -> bool {
        let differs = |a: &Option<Rc<Trm>>, b: &Option<Rc<Trm>>| match (a, b) {
            (None, None) => false,
            (Some(x), Some(y)) => !Rc::ptr_eq(x, y),
            _ => true,
        };
        let l_typ = &prim[fk - 1];
        let mut l_subst = self.subst.clone();
        let t = l_subst[fk].clone().expect("MizAssert 2536");
        let mut w = self.get_trm_type(&t);
        let clu = w.upper.clone();
        w.upper = self.round_up_with(clu, &w);
        self.subst = l_subst;
        let decreasing = l_typ.lower.items.is_empty()
            || l_typ
                .lower
                .is_subset_of_es(&self.tabs, &mut self.subst, &w.upper, true);
        if !decreasing {
            return false;
        }
        l_subst = self.subst.clone();
        let exactly = self.exactly[fk];
        if !exactly {
            match self.tabs.widening_of(l_typ, w, self.bound_var_nbr) {
                None => return false,
                Some(x) => w = x,
            }
        }
        if comp_es_typ(&self.tabs, &mut self.subst, l_typ, &w, exactly)
            && (fk == 1 || self.check_arg_type(prim, fk - 1))
        {
            return true;
        }
        for i in 1..fk {
            if differs(&self.subst[i], &l_subst[i]) {
                self.subst[i] = None;
            }
        }
        if exactly {
            return false;
        }
        if l_typ.sort != IK_TYP_MODE
            || self.tabs.original_nr(ConstructorsKind::Mode, l_typ.mod_nr) != 0
        {
            return false;
        }
        loop {
            if w.sort == IK_TYP_MODE && w.mod_nr == self.tabs.rq(RQ_ANY) {
                return false;
            }
            let s = self
                .tabs
                .widening(&w, self.bound_var_nbr)
                .expect("CheckArgType: nil dereference");
            match self.tabs.widening_of(l_typ, s, self.bound_var_nbr) {
                None => return false,
                Some(x) => w = x,
            }
            if comp_es_typ(&self.tabs, &mut self.subst, l_typ, &w, false)
                && (fk == 1 || self.check_arg_type(prim, fk - 1))
            {
                return true;
            }
            for i in 1..fk {
                if differs(&self.subst[i], &l_subst[i]) {
                    self.subst[i] = None;
                }
            }
        }
    }

    /// CheckLociTypesN: as CheckLociTypes, but all the loci of the list
    /// are substituted
    #[allow(clippy::needless_range_loop)] // parallel arrays indexed as in Pascal
    pub fn check_loci_types_n(&mut self, list: &[Typ]) -> bool {
        enum Step {
            Again(Typ),
            BackTrack,
            Widen,
        }
        let count = list.len();
        let mut l_subst: Vec<Subst> = (0..=count).map(|_| empty_subst()).collect();
        let mut l_subst_typ: Vec<Option<Typ>> = vec![None; count + 1];
        let differs = |a: &Option<Rc<Trm>>, b: &Option<Rc<Trm>>| match (a, b) {
            (None, None) => false,
            (Some(x), Some(y)) => !Rc::ptr_eq(x, y),
            _ => true,
        };
        let mut locus = count;
        'outer: while locus != 0 {
            let t = self.subst[locus].clone().expect("MizAssert 2552");
            l_subst[locus - 1] = self.subst.clone();
            let w = self.get_trm_type(&t);
            locus -= 1;
            self.subst = l_subst[locus].clone();
            let target = &list[locus];
            let decreasing = target.lower.items.is_empty()
                || target
                    .lower
                    .is_subset_of_es(&self.tabs, &mut self.subst, &w.upper, true);
            let mut step = if decreasing {
                l_subst[locus] = self.subst.clone();
                Step::Again(w)
            } else {
                Step::BackTrack
            };
            loop {
                step = match step {
                    Step::Again(w) => {
                        match self.tabs.widening_of(&list[locus], w, self.bound_var_nbr) {
                            Some(w) => {
                                let ok = comp_es_typ(
                                    &self.tabs,
                                    &mut self.subst,
                                    &list[locus],
                                    &w,
                                    false,
                                );
                                l_subst_typ[locus] = Some(w);
                                if ok {
                                    continue 'outer;
                                }
                                for i in 1..=locus {
                                    if differs(&self.subst[i], &l_subst[locus][i]) {
                                        self.subst[i] = None;
                                    }
                                }
                                Step::Widen
                            }
                            None => Step::BackTrack,
                        }
                    }
                    Step::BackTrack => {
                        loop {
                            l_subst_typ[locus] = None;
                            locus += 1;
                            if locus == count {
                                reset_subst(&mut self.subst);
                                return false;
                            }
                            let st = l_subst_typ[locus]
                                .as_ref()
                                .expect("CheckLociTypesN: nil dereference");
                            if (st.sort == IK_TYP_MODE || st.mod_nr != self.tabs.rq(RQ_ANY))
                                && list[locus].sort == IK_TYP_MODE
                                && self
                                    .tabs
                                    .original_nr(ConstructorsKind::Mode, list[locus].mod_nr)
                                    == 0
                            {
                                break;
                            }
                        }
                        Step::Widen
                    }
                    Step::Widen => {
                        let st = l_subst_typ[locus]
                            .take()
                            .expect("CheckLociTypesN: nil dereference");
                        match self.tabs.widening(&st, self.bound_var_nbr) {
                            None => Step::BackTrack,
                            Some(w) => {
                                for i in 1..=locus {
                                    if differs(&self.subst[i], &l_subst[locus][i]) {
                                        self.subst[i] = None;
                                    }
                                }
                                Step::Again(w)
                            }
                        }
                    }
                };
            }
        }
        true
    }

    /// MotherStructNr: the first structure with the selector among its
    /// fields (an inaccessible selector is the error 135)
    pub fn mother_struct_nr(&mut self, selector: i32) -> i32 {
        let n = self.tabs.constr[ConstructorsKind::StructMode.index()].len();
        for k in 1..n {
            let s = self.tabs.at(ConstructorsKind::StructMode, k as i32);
            if s.structure
                .as_ref()
                .expect("not a structure")
                .fields
                .contains(&selector)
            {
                return k as i32;
            }
        }
        self.err_imm(135);
        0
    }

    /// ReconSelectTrm: the selector applied to `last_arg`, with the
    /// arguments of `typ` widened to the selector's structure
    pub fn recon_select_trm(&mut self, selector: i32, last_arg: Trm, typ: &Typ) -> Option<Trm> {
        assert!(typ.sort == IK_TYP_STRUCT, "MizAssert 2554");
        let m = self.mother_struct_nr(selector);
        if m == 0 {
            return None;
        }
        let ms = new_standard_typ(
            IK_TYP_STRUCT,
            AttrCollection::new(),
            AttrCollection::new(),
            m,
            Vec::new(),
        );
        let t = self.tabs.widening_of_ref(&ms, typ, self.bound_var_nbr)?;
        let mut args = t.into_owned().args;
        args.push(last_arg);
        Some(new_loc_func_trm(IK_TRM_SELECTOR, selector, args))
    }

    /// ReconAggregTrm: the aggregate of the structure `structure` built
    /// from the selectors of `last_arg` (of type `typ`)
    pub fn recon_aggreg_trm(&mut self, structure: i32, last_arg: &Trm, typ: Typ) -> Trm {
        let st = self.tabs.at(ConstructorsKind::StructMode, structure);
        let s = st.structure.as_ref().expect("not a structure");
        if s.fields.is_empty() {
            return new_incor_trm();
        }
        let aggr_nr = s.struct_mode_aggr_nr;
        if aggr_nr == 0 {
            return new_incor_trm();
        }
        let t1 = new_standard_typ(
            IK_TYP_STRUCT,
            AttrCollection::new(),
            AttrCollection::new(),
            structure,
            Vec::new(),
        );
        let Some(l_typ) = self.tabs.widening_of(&t1, typ, self.bound_var_nbr) else {
            return new_incor_trm();
        };
        let mut list = l_typ.args.clone();
        let mut err = false;
        let coll = self
            .tabs
            .at(ConstructorsKind::Aggregate, aggr_nr)
            .aggregate
            .as_ref()
            .expect("not an aggregate")
            .aggr_coll
            .clone();
        for sel in coll {
            let t = self.recon_select_trm(sel, last_arg.clone(), &l_typ);
            match t {
                None => err = true,
                Some(t) => list.push(t),
            }
            if self.tabs.at(ConstructorsKind::Selector, sel).typ().sort == IK_ERROR {
                err = true;
            }
        }
        if err {
            new_incor_trm()
        } else {
            new_loc_func_trm(IK_TRM_AGGREG, aggr_nr, list)
        }
    }
}

/// PatternObj (fFormat is not used by the analyzer)
#[derive(Clone, Debug)]
pub struct Pattern {
    pub kind: crate::enums::NotationKind,
    pub article: Vec<u8>,
    pub abs_nr: i32,
    pub form_nr: i32,
    /// rConstr (Kind, Nr)
    pub rconstr_kind: u8,
    pub rconstr_nr: i32,
    pub redef_nr: i32,
    pub prim_types: Vec<Typ>,
    pub visible: Vec<i32>,
    pub antonymic: bool,
    pub expansion: Option<Typ>,
}

/// ChangeBound: bound variables are shifted by BoundVarNbr
pub fn change_bound(t: &mut Trm, bound_var_nbr: i32) {
    if t.sort == IK_TRM_BOUND {
        if let TrmKind::Var { nr } = &mut t.kind {
            *nr += bound_var_nbr;
        }
    }
}

impl Trm {
    /// VarTrmPtr(fTrm)^.VarNr (mutable)
    pub fn var_nr_mut(&mut self) -> &mut i32 {
        match &mut self.kind {
            TrmKind::Var { nr } => nr,
            _ => panic!("VarNr of a non-variable term (sort {})", self.sort),
        }
    }
}

// ---------------------------------------------------------------------
// Strict equality (StrictEqTrm, StrictEqTyp, StrictEqFrm, StrictEqAttr):
// as EqTrm..., but the constructors are not adjusted (redefinitions are
// different) and inferred constants are compared by number only.

/// EqualClusters with an arbitrary attribute equality
pub fn equal_clusters(t1: &Typ, t2: &Typ, mut eq: impl FnMut(&Attr, &Attr) -> bool) -> bool {
    t1.lower.is_subset_of(&t2.upper, &mut eq) && t2.lower.is_subset_of(&t1.upper, &mut eq)
}

/// StrictEqTrmList
pub fn strict_eq_trm_list(tabs: &Tables, l1: &[Trm], l2: &[Trm]) -> bool {
    equate_trm_lists(l1, l2, |a, b| strict_eq_trm(tabs, a, b))
}

/// StrictEqAttr: the numbers are not adjusted
pub fn strict_eq_attr(tabs: &Tables, a1: &Attr, a2: &Attr) -> bool {
    a1.nr == a2.nr && a1.neg == a2.neg && strict_eq_trm_list(tabs, &a1.args, &a2.args)
}

/// StrictEqTyp: the clusters with StrictEqAttr, but the arguments with
/// EqTrmList (not StrictEqTrmList), as in Pascal
pub fn strict_eq_typ(tabs: &Tables, t1: &Typ, t2: &Typ) -> bool {
    if t1.sort != t2.sort {
        return false;
    }
    match t1.sort {
        IK_TYP_MODE | IK_TYP_STRUCT => {
            t1.mod_nr == t2.mod_nr
                && equal_clusters(t1, t2, |a, b| strict_eq_attr(tabs, a, b))
                && eq_trm_list(tabs, &t1.args, &t2.args)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2004: StrictEqTyp of sort {s}"),
    }
}

/// StrictEqTrm (Fraenkel terms and choice terms compare their types and
/// the comprehension formula with EqTyp, EqFrm)
pub fn strict_eq_trm(tabs: &Tables, t1: &Trm, t2: &Trm) -> bool {
    let t1 = skip_priv_func(t1);
    let t2 = skip_priv_func(t2);
    if t1.sort != t2.sort {
        return false;
    }
    match t1.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
        | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL => t1.var_nr() == t2.var_nr(),
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR | IK_TRM_FUNCTOR => {
            let (n1, a1) = t1.func();
            let (n2, a2) = t2.func();
            n1 == n2 && strict_eq_trm_list(tabs, a1, a2)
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
            l1.len() == l2.len()
                && l2.iter().zip(l1).all(|(a, b)| eq_typ(tabs, a, b))
                && strict_eq_trm(tabs, s1, s2)
                && eq_frm(tabs, c1, c2)
        }
        IK_TRM_CHOICE => {
            let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) = (&t1.kind, &t2.kind)
            else {
                unreachable!()
            };
            eq_typ(tabs, y1, y2)
        }
        IK_TRM_IT | IK_ERROR => true,
        s => panic!("RunTimeError 2050: StrictEqTrm of sort {s}"),
    }
}

/// StrictEqFrm
pub fn strict_eq_frm(tabs: &Tables, f1: &Frm, f2: &Frm) -> bool {
    let f1 = skip_loc_pred(f1);
    let f2 = skip_loc_pred(f2);
    if f1.sort != f2.sort {
        return false;
    }
    match f1.sort {
        IK_FRM_VERUM | IK_FRM_THESIS => true,
        IK_FRM_NEG => strict_eq_frm(tabs, f1.neg_arg(), f2.neg_arg()),
        IK_FRM_QUAL => {
            let (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("StrictEqFrm: bad qualifying formula")
            };
            strict_eq_trm(tabs, t1, t2) && strict_eq_typ(tabs, y1, y2)
        }
        IK_FRM_CONJ => {
            let (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("StrictEqFrm: bad conjunction")
            };
            if c1.len() == c2.len() {
                return c1.iter().zip(c2).all(|(a, b)| strict_eq_frm(tabs, a, b));
            }
            let (l1, l2) = (flatten_conjuncts(c1), flatten_conjuncts(c2));
            l1.len() == l2.len() && l1.iter().zip(&l2).all(|(a, b)| strict_eq_frm(tabs, a, b))
        }
        IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED | IK_FRM_ATTR => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            n1 == n2 && strict_eq_trm_list(tabs, a1, a2)
        }
        IK_FRM_PRED => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            if n1 != n2 {
                return false;
            }
            if n1 == tabs.rq(crate::builtin::RQ_EQUALS_TO) {
                assert!(
                    a1.len() >= 2 && a2.len() >= 2,
                    "StrictEqFrm: nil dereference"
                );
                (strict_eq_trm(tabs, &a1[0], &a2[0]) && strict_eq_trm(tabs, &a1[1], &a2[1]))
                    || (strict_eq_trm(tabs, &a1[1], &a2[0]) && strict_eq_trm(tabs, &a1[0], &a2[1]))
            } else {
                strict_eq_trm_list(tabs, a1, a2)
            }
        }
        IK_FRM_UNIV => {
            let (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("StrictEqFrm: bad universal formula")
            };
            strict_eq_typ(tabs, y1, y2) && strict_eq_frm(tabs, s1, s2)
        }
        IK_FRM_FLEX_CONJ => {
            let (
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
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("StrictEqFrm: bad flex formula")
            };
            strict_eq_frm(tabs, l1, l2)
                && strict_eq_frm(tabs, r1, r2)
                && strict_eq_frm(tabs, e1, e2)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2049: StrictEqFrm of sort {s}"),
    }
}

/// The conjuncts with the conjunctions among them (after SkipLocPred)
/// replaced by their conjuncts (one level), as EqFrm and StrictEqFrm
/// compare conjunctions of different lengths
pub fn flatten_conjuncts(c: &[Frm]) -> Vec<&Frm> {
    let mut v = Vec::new();
    for f in c {
        let f = skip_loc_pred(f);
        match &f.kind {
            FrmKind::Conj { conjuncts } if f.sort == IK_FRM_CONJ => v.extend(conjuncts.iter()),
            _ => v.push(f),
        }
    }
    v
}

// ---------------------------------------------------------------------
// The part of correl the definitional blocks of the analyzer use
// (step 2b-2): ChangeToLoci, NewExis, AddToTrmList, CreateArgList1,
// AdjustAttrFrm, the constructors made from patterns (InitForPattern),
// the clusters registered in the article (RegisterCluster) and
// ReductionAllowed.

/// ChangeToLoci: a constant above gDefBase that is a locus
/// (nSkelConstNr <> 0) becomes that locus
pub fn change_to_loci(t: &mut Trm, fixed_var: &[FixedVarRec], def_base: i32) {
    if t.sort == IK_TRM_CONSTANT {
        let nr = t.var_nr();
        if nr > def_base {
            let sk = fixed_var[nr as usize].skel_const_nr;
            if sk != 0 {
                t.sort = IK_TRM_LOCUS;
                *t.var_nr_mut() = sk;
            }
        }
    }
}

pub const PID_EX: i32 = -1;
pub const PID_EX_UNIV: i32 = -2;
pub const PID_EX_INNER_NOT: i32 = -3;

/// NewExis
pub fn new_exis(typ: Typ, f: Frm) -> Frm {
    let mut neg1 = new_neg_dis(f);
    set_pid_if_kind(&mut neg1, IK_FRM_NEG, PID_EX_INNER_NOT);
    let mut univ = new_univ(typ, neg1);
    set_pid_if_kind(&mut univ, IK_FRM_UNIV, PID_EX_UNIV);
    let mut neg2 = new_neg(univ);
    set_pid_if_kind(&mut neg2, IK_FRM_NEG, PID_EX);
    neg2
}

/// InCorrTrmList: the list of one incorrect term
pub fn incorr_trm_list() -> TrmList {
    vec![new_incor_trm()]
}

/// AddToTrmList: an incorrect term gives InCorrTrmList
pub fn add_to_trm_list(mut l: TrmList, t: Trm) -> TrmList {
    if t.sort == IK_ERROR {
        return incorr_trm_list();
    }
    l.push(t);
    l
}

/// CreateArgList1: the terms of gSubstTrm that are not nil
pub fn create_arg_list1(subst: &Subst) -> TrmList {
    (1..=2 * MAX_ARG_NBR)
        .filter_map(|k| subst[k].as_ref().map(|t| (**t).clone()))
        .collect()
}

impl Tables {
    /// AdjustAttrFrm
    pub fn adjust_attr_frm_owned(&self, f: &Frm) -> (i32, TrmList) {
        let (nr, args) = f.pred();
        let c = self.at(ConstructorsKind::Attribute, nr);
        if c.which_constr_nr != 0 {
            let n = c.superfluous as usize;
            assert!(n <= args.len(), "nil dereference in AdjustAttrFrm");
            (c.which_constr_nr, args[n..].to_vec())
        } else {
            (nr, args.clone())
        }
    }
}

/// PropertiesRec
#[derive(Clone, Copy, Debug, Default)]
pub struct PropertiesRec {
    pub properties: PropertySet,
    pub first_arg: i32,
    pub second_arg: i32,
}

impl Constr {
    /// ConstrObj.SetProperties
    pub fn set_properties(&mut self, p: PropertiesRec) {
        self.properties = p.properties;
        self.first_arg = p.first_arg;
        self.second_arg = p.second_arg;
    }

    /// ConstrObj.GetProperties
    pub fn get_properties(&self) -> PropertiesRec {
        PropertiesRec {
            properties: self.properties,
            first_arg: self.first_arg,
            second_arg: self.second_arg,
        }
    }

    /// ConstrObj.SetRedef (fSuperfluous is a byte)
    pub fn set_redef(&mut self, which: i32, superfluous: i32) {
        self.which_constr_nr = which;
        self.superfluous = superfluous as u8;
    }
}

impl Kernel {
    /// ChangeToLoci over a term (with this kernel's FixedVar, gDefBase)
    pub fn trm_to_loci(&self, t: &mut Trm) {
        let (fv, db) = (&self.fixed_var, self.def_base);
        within_trm(t, &mut |x| change_to_loci(x, fv, db));
    }

    /// TypObj.WithinType(ChangeToLoci)
    pub fn typ_to_loci(&self, t: &mut Typ) {
        let (fv, db) = (&self.fixed_var, self.def_base);
        within_typ(t, &mut |x| change_to_loci(x, fv, db));
    }

    /// WithinFormula(ChangeToLoci)
    pub fn frm_to_loci(&self, f: &mut Frm) {
        let (fv, db) = (&self.fixed_var, self.def_base);
        within_frm(f, &mut |x| change_to_loci(x, fv, db));
    }

    /// WithinAttrCollection(ChangeToLoci)
    pub fn cluster_to_loci(&self, c: &mut AttrCollection) {
        let (fv, db) = (&self.fixed_var, self.def_base);
        within_attr_coll(c, &mut |x| change_to_loci(x, fv, db));
    }

    /// ConstrObj.InitForPattern (kinds without a type) and
    /// ConstrTypObj.InitForPattern (`typ`: fConstrTyp is its copy with
    /// ChangeToLoci); StructConstrObj and AggrConstrObj get their empty
    /// parts.
    pub fn constr_for_pattern(
        &self,
        kind: ConstructorsKind,
        abs_nr: i32,
        article: &[u8],
        prim: &[Typ],
        typ: Option<&Typ>,
    ) -> Constr {
        let mut c = Constr::new(kind, abs_nr, article.to_vec());
        c.primaries = prim.to_vec();
        if let Some(t) = typ {
            let mut t = t.clone();
            self.typ_to_loci(&mut t);
            c.constr_typ = Some(t);
        }
        c
    }

    /// RClusterObj.RegisterCluster
    pub fn register_rcluster(
        &mut self,
        abs_nr: i32,
        article: &[u8],
        clu: &AttrCollection,
        prim: Vec<Typ>,
        typ: &Typ,
    ) -> RCluster {
        self.set_loc_arg_typ(&prim);
        let bvn = self.bound_var_nbr;
        let mut lower = clu.clone();
        lower.enlarge_by(&self.tabs, &typ.upper, &mut CopyCtx::plain(bvn));
        let mut upper = clu.clone();
        upper.enlarge_by(&self.tabs, &typ.upper, &mut CopyCtx::plain(bvn));
        let mut upper = self.round_up_with(upper, typ);
        if !upper.consistent {
            let pos = self.cur_pos;
            self.error(pos, 95);
        }
        self.cluster_to_loci(&mut lower);
        self.cluster_to_loci(&mut upper);
        let mut l_typ = self.tabs.adjusted_type(typ);
        l_typ.lower = AttrCollection::new();
        l_typ.upper = AttrCollection::new();
        self.typ_to_loci(&mut l_typ);
        RCluster {
            abs_nr,
            article: article.to_vec(),
            primaries: prim,
            consequent: ClusterRec {
                lower,
                upper: RefCell::new(upper),
            },
            cluster_type: l_typ,
        }
    }

    /// CClusterObj.RegisterCluster
    pub fn register_ccluster(
        &mut self,
        abs_nr: i32,
        article: &[u8],
        clu1: AttrCollection,
        clu2: AttrCollection,
        prim: Vec<Typ>,
        typ: &Typ,
    ) -> CCluster {
        let mut antecedent = clu1;
        let mut lower = clu2;
        let mut upper = lower.clone();
        let mut cluster_type = typ.clone();
        self.cluster_to_loci(&mut lower);
        self.cluster_to_loci(&mut upper);
        self.typ_to_loci(&mut cluster_type);
        self.cluster_to_loci(&mut antecedent);
        CCluster {
            abs_nr,
            article: article.to_vec(),
            primaries: prim,
            antecedent,
            consequent: ClusterRec {
                lower,
                upper: RefCell::new(upper),
            },
            cluster_type,
        }
    }

    /// FClusterObj.RegisterCluster
    pub fn register_fcluster(
        &mut self,
        abs_nr: i32,
        article: &[u8],
        clu: &AttrCollection,
        prim: Vec<Typ>,
        trm: &Trm,
        typ: Option<&Typ>,
    ) -> FCluster {
        match trm.sort {
            IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG => {
                let mut cluster_term = if trm.sort == IK_TRM_FUNCTOR {
                    let (nr, args) = self.tabs.adjust_trm(trm);
                    new_func_trm(nr, args.to_vec())
                } else {
                    trm.clone()
                };
                self.set_loc_arg_typ(&prim);
                let mut cluster_type = typ.cloned();
                let l_typ = match &cluster_type {
                    Some(t) => t.clone(),
                    None => self.round_up_trm_type(&cluster_term),
                };
                let mut lower = clu.clone();
                let mut upper = clu.clone();
                upper.enlarge_by(
                    &self.tabs,
                    &l_typ.upper,
                    &mut CopyCtx::plain(self.bound_var_nbr),
                );
                let mut upper = self.round_up_with(upper, &l_typ);
                if !upper.consistent {
                    let pos = self.cur_pos;
                    self.error(pos, 95);
                }
                self.trm_to_loci(&mut cluster_term);
                self.cluster_to_loci(&mut lower);
                self.cluster_to_loci(&mut upper);
                if let Some(t) = cluster_type.as_mut() {
                    self.typ_to_loci(t);
                }
                FCluster {
                    abs_nr,
                    article: article.to_vec(),
                    primaries: prim,
                    consequent: ClusterRec {
                        lower,
                        upper: RefCell::new(upper),
                    },
                    cluster_term,
                    cluster_type,
                }
            }
            _ => FCluster {
                abs_nr,
                article: article.to_vec(),
                primaries: Vec::new(),
                consequent: ClusterRec {
                    lower: AttrCollection::new(),
                    upper: RefCell::new(AttrCollection::new()),
                },
                cluster_term: new_incor_trm(),
                cluster_type: None,
            },
        }
    }

    /// ReductionAllowed: whether `t2` is a strict subterm of `t1` (a
    /// functor term); a choice or Fraenkel term in an argument list is
    /// the error 258 (at CurPos) and ends the search of that list
    pub fn reduction_allowed(&mut self, t1: &Trm, t2: &Trm) -> bool {
        if t1.sort != IK_TRM_FUNCTOR {
            return false;
        }
        let mut found = false;
        let (_, a1) = self.tabs.adjust_trm(t1);
        let a1 = a1.to_vec();
        self.is_subterm_list(&a1, t2, &mut found)
    }

    fn is_subterm_list(&mut self, l: &[Trm], t: &Trm, found: &mut bool) -> bool {
        if *found {
            return true;
        }
        for x in l {
            if x.sort == IK_TRM_CHOICE || x.sort == IK_TRM_FRAENKEL {
                let pos = self.cur_pos;
                self.error(pos, 258);
                break;
            }
            if eq_trm(&self.tabs, x, t) {
                *found = true;
                break;
            }
            self.is_subterm(x, t, found);
        }
        *found
    }

    fn is_subterm(&mut self, t1: &Trm, t2: &Trm, found: &mut bool) -> bool {
        if *found {
            return true;
        }
        let t1 = skip_priv_func(t1);
        let t2 = skip_priv_func(t2);
        match t1.sort {
            IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_EQ_CONST | IK_TRM_FREE_VAR
            | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL | IK_TRM_INF_CONST => {
                let e = eq_trm(&self.tabs, t1, t2);
                if e {
                    *found = true;
                }
                e
            }
            IK_TRM_FUNCTOR | IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC
            | IK_TRM_SELECTOR => {
                let args = t1.func().1.clone();
                self.is_subterm_list(&args, t2, found)
            }
            IK_TRM_CHOICE | IK_TRM_FRAENKEL | IK_TRM_IT | IK_ERROR => false,
            s => panic!("RunTimeError 2052: IsSubterm of sort {s}"),
        }
    }
}

// ---------------------------------------------------------------------
// The checker stage (step 2a-1): the inference constants (ConstDefObj,
// InferConstDef), MLexemAndListList, the expanding copies (CopyExp...),
// ExpPrivFuncInTrm and the other procedures of correl it reaches

/// ConstDefObj (the items of InferConstDef)
#[derive(Clone, Debug)]
pub struct ConstDef {
    pub def: Trm,
    /// fEqConst (a NatSet)
    pub eq_const: NatSet,
    /// nSetting (-1 by Init)
    pub setting: i32,
    pub typ: Typ,
    pub determined: bool,
    /// fNumericValue (set only when determined: undefined otherwise in
    /// Pascal, zero here)
    pub numeric_value: RComplex,
}

impl ConstDef {
    /// ConstDefObj.Init
    pub fn new(def: Trm, typ: Typ) -> ConstDef {
        ConstDef {
            def,
            eq_const: NatSet::default(),
            setting: -1,
            typ,
            determined: false,
            numeric_value: mizar_numbers::c_zero(),
        }
    }
}

/// InferConstDef: an MSortedExtList ordered by CompConstDef (CompTrms of
/// fDef). `items` are in insertion order (Items; an InfConst term's
/// VarNr is an index here), `index` is fIndex (the sorted order, equal
/// constants in insertion order).
#[derive(Debug, Default)]
pub struct InferConstDefList {
    pub items: Vec<ConstDef>,
    pub index: Vec<usize>,
}

impl InferConstDefList {
    /// MSortedExtList.FreeItemsFrom: the constants from `index` on are
    /// disposed (MizAssert coSortedListError if the sorted index does
    /// not then hold exactly the others)
    pub fn free_items_from(&mut self, index: i32) {
        let index = usize::try_from(index).expect("InferConstDef.FreeItemsFrom: negative index");
        if index == self.items.len() {
            return;
        }
        self.items.truncate(index);
        self.index.retain(|&i| i < index);
        assert!(self.index.len() == index, "ListError coSortedListError");
    }
}

impl Tables {
    /// InferConstDef.Items^\[nr]
    pub fn infer_const(&self, nr: i32) -> &ConstDef {
        usize::try_from(nr)
            .ok()
            .and_then(|i| self.infer_const_def.items.get(i))
            .unwrap_or_else(|| panic!("InferConstDef index {nr} out of range"))
    }

    /// InferConstDef.Find: whether a constant with the definition `key`
    /// exists, and the leftmost position (in the sorted order) not below
    /// it; the constant is Items^\[fIndex^\[position]].
    pub fn infer_const_find(&self, key: &Trm) -> (bool, usize) {
        let l = &self.infer_const_def;
        let mut found = false;
        let mut lo: isize = 0;
        let mut hi: isize = l.index.len() as isize - 1;
        while lo <= hi {
            let i = (lo + hi) >> 1;
            let c = comp_trms(self, true, &l.items[l.index[i as usize]].def, key);
            if c < 0 {
                lo = i + 1;
            } else {
                hi = i - 1;
                if c == 0 {
                    found = true;
                }
            }
        }
        (found, lo as usize)
    }

    /// InferConstDef.Insert (InsertExt + AddExtObject: placed after the
    /// equal ones, FindRight)
    pub fn infer_const_insert(&mut self, c: ConstDef) {
        let (found, mut i) = self.infer_const_find(&c.def);
        if found {
            let l = &self.infer_const_def;
            while i < l.index.len() && comp_trms(self, true, &l.items[l.index[i]].def, &c.def) == 0
            {
                i += 1;
            }
        }
        let n = self.infer_const_def.items.len();
        self.infer_const_def.index.insert(i, n);
        self.infer_const_def.items.push(c);
    }

    /// AdjustedNr
    pub fn adjusted_nr(&self, c: ConstructorsKind, nr: i32) -> i32 {
        let w = self.at(c, nr).which_constr_nr;
        if w == 0 {
            nr
        } else {
            w
        }
    }

    /// AdjustedFuncNr
    pub fn adjusted_func_nr(&self, t: &Trm) -> i32 {
        match t.sort {
            IK_TRM_FUNCTOR => self.adjusted_nr(ConstructorsKind::Functor, t.func().0),
            IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_SELECTOR => t.func().0,
            _ => 0,
        }
    }
}

/// MLexemAndListList: the lists (fList) of the lexems in the order the
/// lexems were inserted (Items); a lexem is found through the sorted
/// index (MSortedLexemList).
#[derive(Debug)]
pub struct LexemAndListList<T> {
    pub items: Vec<((u8, i32), Vec<T>)>,
    index: std::collections::BTreeMap<(u8, i32), usize>,
}

impl<T> Default for LexemAndListList<T> {
    fn default() -> Self {
        LexemAndListList {
            items: Vec::new(),
            index: Default::default(),
        }
    }
}

impl<T> LexemAndListList<T> {
    /// ObjectOf(aLexem)^.fList (None for nil)
    pub fn object_of(&self, kind: u8, nr: i32) -> Option<&Vec<T>> {
        self.index.get(&(kind, nr)).map(|&i| &self.items[i].1)
    }

    /// InsertAtLexem
    pub fn insert_at_lexem(&mut self, kind: u8, nr: i32, item: T) {
        let n = self.items.len();
        let i = *self.index.entry((kind, nr)).or_insert(n);
        if i == n {
            self.items.push(((kind, nr), Vec::new()));
        }
        self.items[i].1.push(item);
    }
}

impl Kernel {
    /// InstSubstTrm: Instantiation\[k] is gSubstTrm\[k] up to the first nil
    pub fn inst_subst_trm(&self, t: &Trm) -> Trm {
        let mut inst: Vec<Option<&Trm>> = vec![None; MAX_INST_TRM_NBR + 1];
        for k in 1..=2 * MAX_ARG_NBR {
            match &self.subst[k] {
                Some(x) => inst[k] = Some(x),
                None => break,
            }
        }
        copy_term(t, &mut CopyCtx::inst(&inst, self.bound_var_nbr))
    }
}

/// ChChangeBound: the bound variables above `bound_var_nbr` are shifted
/// down by it
pub fn ch_change_bound(t: &mut Trm, bound_var_nbr: i32) {
    if t.sort == IK_TRM_BOUND && t.var_nr() > bound_var_nbr {
        *t.var_nr_mut() -= bound_var_nbr;
    }
}

/// The numbers of the private predicates and functors (defpred, deffunc)
/// that CopyExp... leaves: up to `preds` and `funcs`
#[derive(Clone, Copy, Default)]
pub struct Privates {
    pub preds: i32,
    pub funcs: i32,
}

/// CopyExpTrmList
pub fn copy_exp_trm_list(l: &[Trm]) -> TrmList {
    copy_exp_trm_list_outside(l, Privates::default())
}

/// CopyExpTyp
pub fn copy_exp_typ(t: &Typ) -> Typ {
    copy_exp_typ_outside(t, Privates::default())
}

/// CopyExpFrm: private predicates are replaced by their expansions,
/// conjunctions are flattened one level
pub fn copy_exp_frm(f: &Frm) -> Frm {
    copy_exp_frm_outside(f, Privates::default())
}

/// CopyExpTrm: private functors are replaced by their expansions
pub fn copy_exp_trm(t: &Trm) -> Trm {
    copy_exp_trm_outside(t, Privates::default())
}

/// CopyExpTrmList, see `copy_exp_frm_outside`
fn copy_exp_trm_list_outside(l: &[Trm], keep: Privates) -> TrmList {
    l.iter().map(|t| copy_exp_trm_outside(t, keep)).collect()
}

/// CopyExpCluster (fConsistent kept)
fn copy_exp_cluster_outside(c: &AttrCollection, keep: Privates) -> AttrCollection {
    AttrCollection {
        items: c
            .items
            .iter()
            .map(|a| Attr {
                nr: a.nr,
                neg: a.neg,
                args: copy_exp_trm_list_outside(&a.args, keep),
                patt_nr: 0,
            })
            .collect(),
        consistent: c.consistent,
    }
}

/// CopyExpTyp
pub fn copy_exp_typ_outside(t: &Typ, keep: Privates) -> Typ {
    new_typ(
        t.sort,
        copy_exp_cluster_outside(&t.lower, keep),
        copy_exp_cluster_outside(&t.upper, keep),
        t.mod_nr,
        copy_exp_trm_list_outside(&t.args, keep),
    )
}

/// CopyExpFrm, but the private predicates and functors `keep` stay: with
/// those of a block that ends replaced, its thesis can be used outside
pub fn copy_exp_frm_outside(f: &Frm, keep: Privates) -> Frm {
    match (&f.kind, f.sort) {
        (FrmKind::Conj { conjuncts }, IK_FRM_CONJ) => {
            let mut l = Vec::with_capacity(conjuncts.len());
            for c in conjuncts {
                let g = copy_exp_frm_outside(c, keep);
                if g.sort == IK_FRM_CONJ {
                    let FrmKind::Conj { conjuncts } = g.kind else {
                        unreachable!()
                    };
                    l.extend(conjuncts);
                } else {
                    l.push(g);
                }
            }
            new_conj_frm_obj(l)
        }
        (FrmKind::Univ { var_id, typ, scope }, IK_FRM_UNIV) => new_frm(
            IK_FRM_UNIV,
            FrmKind::Univ {
                var_id: *var_id,
                typ: Box::new(copy_exp_typ_outside(typ, keep)),
                scope: Box::new(copy_exp_frm_outside(scope, keep)),
            },
        ),
        (FrmKind::Qual { trm, typ }, IK_FRM_QUAL) => new_frm(
            IK_FRM_QUAL,
            FrmKind::Qual {
                trm: Box::new(copy_exp_trm_outside(trm, keep)),
                typ: Box::new(copy_exp_typ_outside(typ, keep)),
            },
        ),
        (FrmKind::Pred { nr, args }, IK_FRM_SCH_PRED | IK_FRM_PRED | IK_FRM_ATTR) => {
            new_pred_frm(f.sort, *nr, copy_exp_trm_list_outside(args, keep), 0)
        }
        (FrmKind::LocPred { nr, args, exp }, IK_FRM_PRIV_PRED) => {
            if exp.sort != IK_ERROR && *nr > keep.preds {
                copy_exp_frm_outside(exp, keep)
            } else {
                new_loc_pred_frm(
                    *nr,
                    copy_exp_trm_list_outside(args, keep),
                    copy_exp_frm_outside(exp, keep),
                )
            }
        }
        (FrmKind::Neg { arg }, IK_FRM_NEG) => new_neg(copy_exp_frm_outside(arg, keep)),
        (
            FrmKind::Flex {
                left_orig,
                right_orig,
                left_trm,
                right_trm,
                expansion,
            },
            IK_FRM_FLEX_CONJ,
        ) => new_flex_frm(
            copy_exp_frm_outside(left_orig, keep),
            copy_exp_frm_outside(right_orig, keep),
            copy_exp_frm_outside(expansion, keep),
            copy_exp_trm_outside(left_trm, keep),
            copy_exp_trm_outside(right_trm, keep),
        ),
        (_, IK_FRM_VERUM) => new_verum(),
        (_, IK_ERROR) => new_incor_frm(),
        (_, s) => panic!("RunTimeError 2643: CopyExpFrm of sort {s}"),
    }
}

/// The same for a term
pub fn copy_exp_trm_outside(t: &Trm, keep: Privates) -> Trm {
    if t.sort == IK_TRM_EQ_CONST {
        return t.clone();
    }
    match (&t.kind, t.sort) {
        (
            TrmKind::Func { nr, args },
            IK_TRM_SCH_FUNC | IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG,
        ) => new_loc_func_trm(t.sort, *nr, copy_exp_trm_list_outside(args, keep)),
        (TrmKind::PrivFunc { nr, args, exp }, IK_TRM_PRIV_FUNC) => {
            if exp.sort != IK_ERROR && *nr > keep.funcs {
                copy_exp_trm_outside(exp, keep)
            } else {
                new_priv_func_trm(
                    *nr,
                    copy_exp_trm_list_outside(args, keep),
                    copy_exp_trm_outside(exp, keep),
                )
            }
        }
        (
            TrmKind::Fraenkel {
                lambda_args,
                scope,
                compr,
                idents,
            },
            IK_TRM_FRAENKEL,
        ) => {
            let args = lambda_args
                .iter()
                .map(|t| copy_exp_typ_outside(t, keep))
                .collect();
            new_fraenkel_trm_i(
                copy_exp_trm_outside(scope, keep),
                copy_exp_frm_outside(compr, keep),
                args,
                idents.clone(),
            )
        }
        (TrmKind::Choice { typ }, IK_TRM_CHOICE) => new_choice_trm(copy_exp_typ_outside(typ, keep)),
        (TrmKind::Qua { trm, typ }, IK_TRM_QUA) => new_qua_trm(
            copy_exp_trm_outside(trm, keep),
            copy_exp_typ_outside(typ, keep),
        ),
        (
            TrmKind::Var { nr },
            IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_NUMERAL
            | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR,
        ) => new_var_trm(t.sort, *nr),
        (_, IK_TRM_IT) => new_it_trm(),
        (_, IK_ERROR) => new_incor_trm(),
        (_, s) => panic!("RunTimeError 2644: CopyExpTrm of sort {s}"),
    }
}

/// ExpPrivFuncInTrmList: lists of MaxElemNbr or more terms are the
/// run-time error 2818 (after the first MaxElemNbr are processed)
fn exp_priv_func_in_trm_list(l: &mut [Trm]) {
    for t in l.iter_mut().take(MAX_ELEM_NBR) {
        exp_priv_func_in_trm(t);
    }
    assert!(l.len() < MAX_ELEM_NBR, "RunTimeError 2818");
}

/// ExpPrivFuncInTyp
fn exp_priv_func_in_typ(t: &mut Typ) {
    for a in t.lower.items.iter_mut().chain(t.upper.items.iter_mut()) {
        exp_priv_func_in_trm_list(&mut a.args);
    }
    if t.sort == IK_TYP_MODE || t.sort == IK_TYP_STRUCT {
        exp_priv_func_in_trm_list(&mut t.args);
    }
}

/// ExpPrivFuncInTrm: the private functors are replaced by their
/// expansions, the comprehension formulas of Fraenkel terms by their
/// CopyExpFrm
pub fn exp_priv_func_in_trm(t: &mut Trm) {
    match t.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
        | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_IT | IK_TRM_NUMERAL | IK_ERROR => {}
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
            let TrmKind::Func { args, .. } = &mut t.kind else {
                unreachable!()
            };
            exp_priv_func_in_trm_list(args);
        }
        IK_TRM_PRIV_FUNC => {
            let TrmKind::PrivFunc { exp, .. } = std::mem::replace(&mut t.kind, TrmKind::Uniq)
            else {
                unreachable!()
            };
            *t = *exp;
            exp_priv_func_in_trm(t);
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
            for a in lambda_args.iter_mut() {
                exp_priv_func_in_typ(a);
            }
            exp_priv_func_in_trm(scope);
            **compr = copy_exp_frm(compr);
        }
        IK_TRM_CHOICE => {
            let TrmKind::Choice { typ } = &mut t.kind else {
                unreachable!()
            };
            exp_priv_func_in_typ(typ);
        }
        s => panic!("RunTimeError 2853: ExpPrivFuncInTrm of sort {s}"),
    }
}

// --- Within... with IncBounVarNbr = true: BoundVarNbr (`bvn`) is
// increased over the quantified types and the lambda arguments, so that
// `p` sees it (ExpandInferConsts, FinishPublicScheme of stdprep).

/// WithinTrm with IncBounVarNbr
pub fn within_trm_inc(t: &mut Trm, bvn: &mut i32, p: &mut dyn FnMut(&mut Trm, i32)) {
    match t.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
        | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_IT => p(t, *bvn),
        IK_TRM_NUMERAL | IK_ERROR => {}
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
            let TrmKind::Func { args, .. } = &mut t.kind else {
                unreachable!()
            };
            within_trm_list_inc(args, bvn, p);
        }
        IK_TRM_PRIV_FUNC => {
            let TrmKind::PrivFunc { args, exp, .. } = &mut t.kind else {
                unreachable!()
            };
            within_trm_list_inc(args, bvn, p);
            within_trm_inc(exp, bvn, p);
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
            for a in lambda_args.iter_mut() {
                *bvn += 1;
                within_typ_inc(a, bvn, p);
            }
            within_trm_inc(scope, bvn, p);
            within_frm_inc(compr, bvn, p);
            *bvn -= lambda_args.len() as i32;
        }
        IK_TRM_CHOICE => {
            let TrmKind::Choice { typ } = &mut t.kind else {
                unreachable!()
            };
            within_typ_inc(typ, bvn, p);
        }
        s => panic!("RunTimeError 2053: WithinTrm of sort {s}"),
    }
}

/// WithinTrmList with IncBounVarNbr
pub fn within_trm_list_inc(l: &mut [Trm], bvn: &mut i32, p: &mut dyn FnMut(&mut Trm, i32)) {
    for t in l.iter_mut().take(MAX_ELEM_NBR) {
        within_trm_inc(t, bvn, p);
    }
    assert!(l.len() < MAX_ELEM_NBR, "RunTimeError 2018");
}

/// WithinTyp with IncBounVarNbr
pub fn within_typ_inc(t: &mut Typ, bvn: &mut i32, p: &mut dyn FnMut(&mut Trm, i32)) {
    for a in t.lower.items.iter_mut() {
        within_trm_list_inc(&mut a.args, bvn, p);
    }
    for a in t.upper.items.iter_mut() {
        within_trm_list_inc(&mut a.args, bvn, p);
    }
    if t.sort == IK_TYP_MODE || t.sort == IK_TYP_STRUCT {
        within_trm_list_inc(&mut t.args, bvn, p);
    }
}

/// WithinFormula with IncBounVarNbr
pub fn within_frm_inc(f: &mut Frm, bvn: &mut i32, p: &mut dyn FnMut(&mut Trm, i32)) {
    match &mut f.kind {
        FrmKind::Qual { trm, typ } => {
            within_trm_inc(trm, bvn, p);
            within_typ_inc(typ, bvn, p);
        }
        FrmKind::Univ { typ, scope, .. } => {
            *bvn += 1;
            within_typ_inc(typ, bvn, p);
            within_frm_inc(scope, bvn, p);
            *bvn -= 1;
        }
        FrmKind::Conj { conjuncts } => {
            for c in conjuncts.iter_mut() {
                within_frm_inc(c, bvn, p);
            }
        }
        FrmKind::Bin { left, right } => {
            within_frm_inc(left, bvn, p);
            within_frm_inc(right, bvn, p);
        }
        FrmKind::Neg { arg } => within_frm_inc(arg, bvn, p),
        FrmKind::Pred { args, .. } => within_trm_list_inc(args, bvn, p),
        FrmKind::LocPred { args, exp, .. } => {
            within_trm_list_inc(args, bvn, p);
            within_frm_inc(exp, bvn, p);
        }
        FrmKind::Uniq => {}
        FrmKind::Flex {
            left_orig,
            right_orig,
            left_trm,
            right_trm,
            expansion,
        } => {
            within_frm_inc(left_orig, bvn, p);
            within_frm_inc(right_orig, bvn, p);
            within_frm_inc(expansion, bvn, p);
            within_trm_inc(left_trm, bvn, p);
            within_trm_inc(right_trm, bvn, p);
        }
    }
}

/// FrRenBound: the bound variables are shifted by gBoundBase
pub fn fr_ren_bound(t: &mut Trm, bound_base: i32) {
    within_trm(t, &mut |x| {
        if x.sort == IK_TRM_BOUND {
            *x.var_nr_mut() += bound_base;
        }
    });
}

/// The definition of the inference constant `nr`, copied, with its bound
/// variables shifted by `bvn` (CopyTerm, gBoundBase:=BoundVarNbr,
/// WithinTerm FrRenBound)
pub fn infer_const_def_at(tabs: &Tables, nr: i32, bvn: i32) -> Trm {
    let mut t = copy_term(&tabs.infer_const(nr).def, &mut CopyCtx::plain(bvn));
    fr_ren_bound(&mut t, bvn);
    t
}

/// ExpandInferConsts (a DoInTrm procedure, used with IncBounVarNbr): an
/// inference constant becomes its definition, expanded in turn
pub fn expand_infer_consts(tabs: &Tables, t: &mut Trm, bvn: i32) {
    if t.sort == IK_TRM_INF_CONST {
        let mut l = infer_const_def_at(tabs, t.var_nr(), bvn);
        let mut b = bvn;
        within_trm_inc(&mut l, &mut b, &mut |x, n| expand_infer_consts(tabs, x, n));
        *t = l;
    }
}
