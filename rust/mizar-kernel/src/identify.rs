//! The objects of kernel/identify.pas: the definientia (DefiniensObj
//! with its DefObj and PartDefObj), the property registrations
//! (PropertyObj), and the identifications and reductions the analyzer
//! registers (IdentifyObj, ReductionObj). Matches, SpreadFrm and
//! MakeDefiniens are in analyzer.rs; the checker's procedures are not
//! ported.

use crate::correl::{Frm, Trm, Typ};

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
