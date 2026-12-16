// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/prepobj.pas: the kinds of the blocks and items of the
//! preparator, with the fields StdBlockObj and StdItemObj (stdprep.pas)
//! add to them. The Start/Finish handlers dispatched by the kinds are
//! the methods of `Prep` in stdprep.rs and mizprep.rs (the virtual
//! methods of PrepBlockObj, StdBlockObj, MizPBlockObj flattened: the
//! checker stage uses only MizP objects).

use crate::correl::{Frm, Trm};
use crate::propcoll::PropositionKind;
use mizar_parser::Position;

/// BlockKind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Main,
    Diffuse,
    Proof,
    Definition,
    Registration,
    Notation,
    Case,
    Suppose,
    PublicScheme,
    CaseList,
}

impl BlockKind {
    /// `in QuotableBlKinds`
    pub fn is_quotable(self) -> bool {
        matches!(self, BlockKind::Diffuse | BlockKind::Proof)
    }
}

/// ItemKind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Generalization,
    ExistentialAssumption,
    Conclusion,
    Assumption,
    SimpleExemplification,
    ExemplificationWithEquality,
    PerCases,
    Case,
    Suppose,
    PrivateStatement,
    Choice,
    Reconsider,
    PrivFuncDefinition,
    PrivPredDefinition,
    ConstantDefinition,
    Scheme,
    Theorem,
    DefTheorem,
    Reservation,
    Section,
    CanceledScheme,
    Canceled,
    CorrCond,
    Correctness,
    Constructor,
    Property,
    Definiens,
    DefExpandMode,
    DefPrAttr,
    RedefPrAttr,
    CanceledDef,
    DefStruct,
    DefMode,
    RedefMode,
    DefFunc,
    DefPred,
    RedefPred,
    RedefFunc,
    FuncSynonym,
    PredSynonym,
    PredAntonym,
    ModeSynonym,
    AttrSynonym,
    AttrAntonym,
    Identify,
    Reduction,
    PropertyReg,
    ExistentialCluster,
    ConditionalCluster,
    FunctorCluster,
    SchemeTypes,
    SchemeStatement,
    SchemePremises,
    IncorrItem,
    Thesis,
}

impl ItemKind {
    /// `in TopItemKind`
    pub fn is_top(self) -> bool {
        use ItemKind::*;
        matches!(
            self,
            Scheme | Theorem | DefTheorem | Reservation | Section | CanceledScheme | Canceled
        )
    }
}

/// The objects in nDefined: a constructor or a cluster defined in the
/// block, as it is in its global list (Constr, RegisteredCluster,
/// ConditionalCluster, FunctorCluster), where the block end renumbers
/// its inference constants in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Defined {
    /// Constr\[kind].Items^\[nr]
    Constr(crate::enums::ConstructorsKind, usize),
    RCluster(usize),
    CCluster(usize),
    FCluster(usize),
}

/// StdItemObj (PrepItemObj with nItemLab)
#[derive(Debug)]
pub struct Item {
    pub kind: ItemKind,
    /// nItemLab
    pub item_lab: i32,
}

/// StdBlockObj (PrepBlockObj with the counts of the global lists
/// stored when a child block is created, -1 otherwise)
#[derive(Debug)]
pub struct Block {
    pub kind: BlockKind,
    /// nCurrItm with its Previous items
    pub items: Vec<Item>,
    pub var_nbr: i32,
    pub infer_const_nbr: i32,
    pub loc_func_nbr: i32,
    /// the same for defpred
    pub loc_pred_nbr: i32,
    pub prop_nbr: i32,
    pub lab_nbr: i32,
    pub label: i32,
    pub start_pos: Position,
    pub thesis_kind: PropositionKind,
    pub thesis: Option<Frm>,
    pub left_side: Option<Trm>,
    pub sch_lab: i32,
    pub sch_err_occ: bool,
    pub defined: Vec<Defined>,
    /// TDemoPBlockObj.nExtLabs (td_prep.pas, trivdemo): the references
    /// of the block's inferences to propositions outside it
    pub ext_labs: Vec<crate::justhan::Reference>,
}

impl Block {
    /// PrepBlockObj.Init with ZeroInit of StdBlockObj.Init
    pub fn new(kind: BlockKind) -> Block {
        Block {
            kind,
            items: Vec::new(),
            var_nbr: 0,
            infer_const_nbr: -1,
            loc_func_nbr: -1,
            loc_pred_nbr: -1,
            prop_nbr: -1,
            lab_nbr: -1,
            label: 0,
            start_pos: Position { line: 0, col: 0 },
            thesis_kind: PropositionKind::Unknown,
            thesis: None,
            left_side: None,
            sch_lab: 0,
            sch_err_occ: false,
            defined: Vec::new(),
            ext_labs: Vec::new(),
        }
    }
}
