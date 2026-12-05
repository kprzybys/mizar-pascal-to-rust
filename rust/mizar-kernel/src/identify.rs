//! The objects of kernel/identify.pas that the environment loads: the
//! definientia (DefiniensObj with its DefObj and PartDefObj) and the
//! property registrations (PropertyObj). The procedures of the unit
//! (identification, reductions, SpreadFrm) are not ported.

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
